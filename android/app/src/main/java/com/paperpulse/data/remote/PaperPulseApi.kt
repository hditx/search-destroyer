package com.paperpulse.data.remote

import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.RecommendationsBundle
import com.paperpulse.domain.model.TopicAffinity
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.prepareGet
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.serialization.kotlinx.json.json
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.core.isEmpty
import io.ktor.utils.io.core.readBytes
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit

@Serializable
data class RegisterRequestDto(
    val email: String,
    val password: String,
    val displayName: String = ""
)

@Serializable
data class LoginRequestDto(
    val email: String,
    val password: String
)

@Serializable
data class RefreshRequestDto(
    val refreshToken: String
)

@Serializable
data class AuthUserDto(
    val id: String,
    val email: String,
    val displayName: String
)

@Serializable
data class AuthResponseDto(
    val accessToken: String,
    val refreshToken: String,
    val expiresInSeconds: Long,
    val user: AuthUserDto
)

@Serializable
data class PaperListDto(
    val items: List<Paper>,
    val nextCursor: String? = null,
    val cached: Boolean = false
)

@Serializable
data class RecordInteractionDto(
    val paperId: String,
    val kind: String
)

@Serializable
data class DismissRecommendationDto(
    val paperId: String? = null,
    val topic: String? = null,
    val reason: String = "less_topic"
)

@Serializable
data class SetInterestsDto(
    val topics: List<String>
)

@Serializable
data class TopicProfileResponseDto(
    val topicProfile: List<TopicAffinity> = emptyList()
)

@Serializable
data class CollectionDto(
    val id: String,
    val name: String,
    val description: String? = null,
    val colorHex: String? = null,
    val paperCount: Int = 0,
    val paperIds: List<String> = emptyList(),
    val createdAt: String? = null,
    val updatedAt: String? = null
)

@Serializable
data class CollectionListDto(
    val items: List<CollectionDto> = emptyList()
)

@Serializable
data class CreateCollectionDto(
    val id: String? = null,
    val name: String,
    val description: String? = null,
    val colorHex: String? = null
)

@Serializable
data class CollectionPaperSyncDto(
    val collectionId: String,
    val paperId: String
)

@Serializable
data class PaperNoteDto(
    val id: String,
    val paperId: String,
    val kind: String,
    val pageNumber: Int? = null,
    val sectionHeading: String? = null,
    val quoteText: String? = null,
    val body: String? = null,
    val colorHex: String? = null,
    val createdAt: String? = null,
    val updatedAt: String? = null
)

@Serializable
data class PaperNoteListDto(
    val items: List<PaperNoteDto> = emptyList()
)

@Serializable
data class CreatePaperNoteDto(
    val id: String? = null,
    val kind: String,
    val pageNumber: Int? = null,
    val sectionHeading: String? = null,
    val quoteText: String? = null,
    val body: String? = null,
    val colorHex: String? = null
)

@Serializable
data class DeleteNoteSyncDto(
    val paperId: String,
    val noteId: String
)

@Serializable
data class UpsertLibraryDto(
    val status: String,
    val progressPct: Int? = null,
    val currentPage: Int? = null,
    val totalPages: Int? = null
)

@Serializable
data class PaperContentDto(
    val kind: String,
    val paperId: String,
    // PDF fields
    val pdfEndpoint: String? = null,
    val contentLength: Long? = null,
    val supportsRange: Boolean = false,
    // Article fields
    val title: String? = null,
    val authors: List<String> = emptyList(),
    val abstractText: String? = null,
    val sections: List<ArticleSection> = emptyList(),
    val sourceUrl: String? = null,
    val extractedAt: String? = null,
    val isPartialFallback: Boolean = false,
    val translatedTo: String? = null
)

class PaperPulseApi(
    private val baseUrlProvider: suspend () -> String,
    private val accessTokenProvider: (suspend () -> String?) = { null },
    private val devUserIdProvider: (suspend () -> String?) = { null }
) {
    private val jsonConfig = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    private val client = HttpClient(OkHttp) {
        engine {
            config {
                connectTimeout(15, TimeUnit.SECONDS)
                readTimeout(60, TimeUnit.SECONDS)
            }
        }
        install(ContentNegotiation) {
            json(jsonConfig)
        }
    }

    private suspend fun io.ktor.client.request.HttpRequestBuilder.attachAuthHeaders() {
        val token = accessTokenProvider()
        if (!token.isNullOrBlank()) {
            header(HttpHeaders.Authorization, "Bearer $token")
            return
        }
        val devUser = devUserIdProvider()
        if (!devUser.isNullOrBlank()) {
            header("X-Dev-User", devUser)
        }
    }

    suspend fun register(email: String, password: String, displayName: String): AuthResponseDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/auth/register") {
            contentType(ContentType.Application.Json)
            setBody(RegisterRequestDto(email = email, password = password, displayName = displayName))
        }.body()
    }

    suspend fun login(email: String, password: String): AuthResponseDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/auth/login") {
            contentType(ContentType.Application.Json)
            setBody(LoginRequestDto(email = email, password = password))
        }.body()
    }

    suspend fun refreshSession(refreshToken: String): AuthResponseDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/auth/refresh") {
            contentType(ContentType.Application.Json)
            setBody(RefreshRequestDto(refreshToken = refreshToken))
        }.body()
    }

    suspend fun logout(refreshToken: String) {
        val base = baseUrlProvider()
        runCatching {
            client.post("$base/v1/auth/logout") {
                contentType(ContentType.Application.Json)
                setBody(RefreshRequestDto(refreshToken = refreshToken))
            }
        }
    }

    suspend fun getRecentPapers(
        topic: String? = null,
        limit: Int = 20,
        cursor: String? = null
    ): PaperListDto {
        val base = baseUrlProvider()
        return client.get("$base/v1/papers/recent") {
            if (!topic.isNullOrBlank()) parameter("topic", topic)
            parameter("limit", limit)
            if (!cursor.isNullOrBlank()) parameter("cursor", cursor)
        }.body()
    }

    suspend fun searchPapers(
        query: String,
        topic: String? = null,
        author: String? = null,
        yearFrom: Int? = null,
        format: PaperFormat? = null,
        limit: Int = 20,
        cursor: String? = null
    ): PaperListDto {
        val base = baseUrlProvider()
        return client.get("$base/v1/papers/search") {
            parameter("q", query)
            if (!topic.isNullOrBlank()) parameter("topic", topic)
            if (!author.isNullOrBlank()) parameter("author", author)
            if (yearFrom != null) parameter("yearFrom", yearFrom)
            if (format != null) parameter("format", if (format == PaperFormat.PDF) "pdf" else "html")
            parameter("limit", limit)
            if (!cursor.isNullOrBlank()) parameter("cursor", cursor)
        }.body()
    }

    suspend fun getRecommendations(limit: Int = 15): RecommendationsBundle {
        val base = baseUrlProvider()
        return client.get("$base/v1/recommendations") {
            attachAuthHeaders()
            parameter("limit", limit)
        }.body()
    }

    suspend fun recordInteraction(paperId: String, kind: String) {
        val base = baseUrlProvider()
        client.post("$base/v1/events/view") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(RecordInteractionDto(paperId = paperId, kind = kind))
        }
    }

    suspend fun dismissRecommendation(
        paperId: String? = null,
        topic: String? = null,
        reason: String = "less_topic"
    ): List<TopicAffinity> {
        val base = baseUrlProvider()
        val resp: TopicProfileResponseDto = client.post("$base/v1/events/dismiss") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(DismissRecommendationDto(paperId = paperId, topic = topic, reason = reason))
        }.body()
        return resp.topicProfile
    }

    suspend fun setManualInterests(topics: List<String>): List<TopicAffinity> {
        val base = baseUrlProvider()
        val resp: TopicProfileResponseDto = client.put("$base/v1/profile/topics") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(SetInterestsDto(topics = topics))
        }.body()
        return resp.topicProfile
    }

    suspend fun upsertLibrary(
        paperId: String,
        status: ReadingStatus,
        progressPct: Int? = null,
        currentPage: Int? = null,
        totalPages: Int? = null
    ) {
        val base = baseUrlProvider()
        client.put("$base/v1/library/$paperId") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(
                UpsertLibraryDto(
                    status = status.apiValue,
                    progressPct = progressPct,
                    currentPage = currentPage,
                    totalPages = totalPages
                )
            )
        }
    }

    suspend fun deleteLibrary(paperId: String) {
        val base = baseUrlProvider()
        client.delete("$base/v1/library/$paperId") {
            attachAuthHeaders()
        }
    }

    suspend fun listCollections(): List<CollectionDto> {
        val base = baseUrlProvider()
        return client.get("$base/v1/collections") {
            attachAuthHeaders()
        }.body<CollectionListDto>().items
    }

    suspend fun createCollection(
        id: String?,
        name: String,
        description: String? = null,
        colorHex: String? = null
    ): CollectionDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/collections") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(CreateCollectionDto(id = id, name = name, description = description, colorHex = colorHex))
        }.body()
    }

    suspend fun deleteCollection(collectionId: String) {
        val base = baseUrlProvider()
        client.delete("$base/v1/collections/$collectionId") {
            attachAuthHeaders()
        }
    }

    suspend fun addPaperToCollection(collectionId: String, paperId: String): CollectionDto {
        val base = baseUrlProvider()
        return client.put("$base/v1/collections/$collectionId/papers/$paperId") {
            attachAuthHeaders()
        }.body()
    }

    suspend fun removePaperFromCollection(collectionId: String, paperId: String) {
        val base = baseUrlProvider()
        client.delete("$base/v1/collections/$collectionId/papers/$paperId") {
            attachAuthHeaders()
        }
    }

    suspend fun listPaperNotes(paperId: String): List<PaperNoteDto> {
        val base = baseUrlProvider()
        return client.get("$base/v1/papers/$paperId/notes") {
            attachAuthHeaders()
        }.body<PaperNoteListDto>().items
    }

    suspend fun createPaperNote(paperId: String, dto: CreatePaperNoteDto): PaperNoteDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/papers/$paperId/notes") {
            attachAuthHeaders()
            contentType(ContentType.Application.Json)
            setBody(dto)
        }.body()
    }

    suspend fun deletePaperNote(paperId: String, noteId: String) {
        val base = baseUrlProvider()
        client.delete("$base/v1/papers/$paperId/notes/$noteId") {
            attachAuthHeaders()
        }
    }

    suspend fun resolveContent(paperId: String, forceExtract: Boolean = false): PaperContentDto {
        val base = baseUrlProvider()
        return client.get("$base/v1/papers/$paperId/content") {
            if (forceExtract) parameter("forceExtract", true)
        }.body()
    }

    suspend fun translatePaper(paperId: String, targetLang: String = "es"): PaperContentDto {
        val base = baseUrlProvider()
        return client.post("$base/v1/papers/$paperId/translate") {
            parameter("target", targetLang)
        }.body()
    }

    suspend fun getPdfPageIndex(paperId: String): PdfPageIndex {
        val base = baseUrlProvider()
        return client.get("$base/v1/papers/$paperId/pages").body()
    }

    suspend fun summarizePaper(paperId: String, lang: String = "es"): PaperSummary {
        val base = baseUrlProvider()
        return client.post("$base/v1/papers/$paperId/summarize") {
            parameter("lang", lang)
        }.body()
    }

    /**
     * Streams a PDF directly to disk with per-file Mutex serialization,
     * %PDF magic-byte verification, atomic rename, and HTTP Range resume support.
     */
    suspend fun downloadPdfResumable(
        pdfEndpoint: String,
        targetFile: File,
        onProgress: suspend (Int) -> Unit
    ) {
        val mutex = fileLocks.computeIfAbsent(targetFile.absolutePath) { Mutex() }
        mutex.withLock {
            if (isValidPdfFile(targetFile)) {
                onProgress(100)
                return
            }

            val base = baseUrlProvider()
            val fullUrl = if (pdfEndpoint.startsWith("http")) pdfEndpoint else "$base$pdfEndpoint"
            targetFile.parentFile?.mkdirs()
            val partFile = File(targetFile.parentFile, "${targetFile.name}.part")
            val existingBytes = if (partFile.exists()) partFile.length() else 0L

            client.prepareGet(fullUrl) {
                if (existingBytes > 0L) {
                    header(HttpHeaders.Range, "bytes=$existingBytes-")
                }
            }.execute { response ->
                val append = response.status == HttpStatusCode.PartialContent && existingBytes > 0L
                if (response.status != HttpStatusCode.OK && response.status != HttpStatusCode.PartialContent) {
                    throw IllegalStateException("PDF download HTTP ${response.status.value}")
                }

                val contentLength = response.headers[HttpHeaders.ContentLength]?.toLongOrNull() ?: -1L
                val totalExpected = if (append && contentLength > 0) existingBytes + contentLength else contentLength

                val channel: ByteReadChannel = response.body()
                var written = if (append) existingBytes else 0L
                var lastReportedPct = -1

                FileOutputStream(partFile, append).use { fos ->
                    while (!channel.isClosedForRead) {
                        val packet = channel.readRemaining(DEFAULT_BUFFER_SIZE.toLong())
                        while (!packet.isEmpty) {
                            val chunk = packet.readBytes()
                            written += chunk.size
                            if (written > SecurityUtils.MAX_PDF_DOWNLOAD_BYTES) {
                                throw IllegalStateException("El archivo PDF supera el límite máximo de 50 MB")
                            }
                            fos.write(chunk)
                            if (totalExpected > 0) {
                                val pct = ((written * 100) / totalExpected).toInt().coerceIn(0, 99)
                                if (pct != lastReportedPct && pct % 5 == 0) {
                                    lastReportedPct = pct
                                    onProgress(pct)
                                }
                            }
                        }
                    }
                    fos.flush()
                }
            }

            if (!isValidPdfFile(partFile)) {
                partFile.delete()
                throw IllegalStateException("El archivo recibido no es un PDF válido")
            }

            if (targetFile.exists()) targetFile.delete()
            if (!partFile.renameTo(targetFile)) {
                partFile.copyTo(targetFile, overwrite = true)
                partFile.delete()
            }
            onProgress(100)
        }
    }

    companion object {
        private val fileLocks = ConcurrentHashMap<String, Mutex>()

        fun isValidPdfFile(file: File): Boolean {
            if (!file.exists() || file.length() < 64L) return false
            return runCatching {
                val header = ByteArray(4)
                FileInputStream(file).use { fis ->
                    val read = fis.read(header)
                    read == 4 && String(header, Charsets.US_ASCII) == "%PDF"
                }
            }.getOrDefault(false)
        }
    }
}
