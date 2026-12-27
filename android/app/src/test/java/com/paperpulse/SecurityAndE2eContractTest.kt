package com.paperpulse

import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.GlossaryTerm
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.OfflineState
import com.paperpulse.domain.model.PaginatedPapers
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperCollection
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.domain.model.PaperNote
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.domain.model.PdfOutlineItem
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.PdfPageText
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.RecommendationItem
import com.paperpulse.domain.model.RecommendationsBundle
import com.paperpulse.domain.model.ResolvedPaperContent
import com.paperpulse.domain.model.TopicAffinity
import com.paperpulse.domain.repository.PaperRepository
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class SecurityAndE2eContractTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun searchSanitizerStripsControlCharsAndCapsLength() {
        val dirty = "parallel\u0000\r\n" + "x".repeat(500)
        val cleaned = SecurityUtils.sanitizeSearchInput(dirty)
        assertEquals(SecurityUtils.MAX_SEARCH_QUERY_LEN, cleaned.length)
        assertFalse(cleaned.contains('\r'))
        assertFalse(cleaned.contains('\n'))
        assertFalse(cleaned.contains('\u0000'))
    }

    @Test
    fun webUrlGuardBlocksDangerousSchemesAndCredentials() {
        assertTrue(SecurityUtils.isSafeWebUrl("https://arxiv.org/abs/2604.01928"))
        assertTrue(SecurityUtils.isSafeWebUrl("http://example.org/paper"))

        val blocked = listOf(
            "javascript:alert(1)",
            "file:///etc/passwd",
            "content://com.paperpulse/secret",
            "intent://scan/#Intent;end",
            "data:text/html,<script>alert(1)</script>",
            "https://user:pass@arxiv.org/abs/1",
            "",
            null
        )
        blocked.forEach { url ->
            assertFalse("Expected URL to be blocked: $url", SecurityUtils.isSafeWebUrl(url))
        }
    }

    @Test
    fun backendUrlPolicyBlocksPublicCleartext() {
        assertTrue(SecurityUtils.isAllowedBackendUrl("http://10.0.2.2:8080"))
        assertTrue(SecurityUtils.isAllowedBackendUrl("http://127.0.0.1:8080"))
        assertTrue(SecurityUtils.isAllowedBackendUrl("http://192.168.1.55:8080"))
        assertTrue(SecurityUtils.isAllowedBackendUrl("https://api.paperpulse.app"))

        assertFalse(SecurityUtils.isAllowedBackendUrl("http://api.paperpulse.app"))
        assertFalse(SecurityUtils.isAllowedBackendUrl("ftp://10.0.2.2:8080"))
        assertFalse(SecurityUtils.isAllowedBackendUrl("https://user:pass@api.paperpulse.app"))
    }

    @Test
    fun offlinePdfPathPreventsDirectoryTraversal() {
        val baseDir = tempFolder.newFolder("offline_papers")
        val payloads = listOf("../../etc/passwd", "../secret", "W1001:es", "a/b/c", "...")
        for (payload in payloads) {
            val resolved = SecurityUtils.safeOfflinePdfFile(baseDir, payload)
            assertTrue(
                "Resolved file escaped baseDir: ${resolved.path}",
                resolved.canonicalPath.startsWith(baseDir.canonicalPath + File.separator)
            )
            assertTrue(resolved.name.endsWith(".pdf"))
        }
    }

    @Test
    fun pdfMagicByteValidationRejectsHtmlDisguisedAsPdf() {
        val fakePdf = tempFolder.newFile("fake.pdf")
        fakePdf.writeText("<html><body>Access Denied 403</body></html>".repeat(5))
        assertFalse(PaperPulseApi.isValidPdfFile(fakePdf))

        val validPdf = tempFolder.newFile("real.pdf")
        validPdf.writeBytes("%PDF-1.7\n".toByteArray() + ByteArray(128) { 0x20 })
        assertTrue(PaperPulseApi.isValidPdfFile(validPdf))
    }

    @Test
    fun endToEndOfflineRepositoryFlowContract() = runTest {
        val repo = InMemoryFakeRepository(tempFolder.newFile("sample.pdf").apply {
            writeBytes("%PDF-1.7\n".toByteArray() + ByteArray(128) { 0x20 })
        })

        // 1. Search by single word returns paginated tagged papers
        val page = repo.searchPapers(query = "marketing").getOrThrow()
        assertEquals(1, page.items.size)
        assertEquals("Marketing", page.items[0].displayFieldTag)
        assertEquals("2", page.nextCursor)

        // 2. Save paper to library -> auto-queues offline
        val paper = page.items[0]
        repo.savePaperToLibrary(paper, ReadingStatus.TO_READ, triggerOfflineDownload = true)
        assertEquals(OfflineState.READY_PDF, repo.snapshotLibrary()[paper.id]?.offlineState)

        // 3. Open in reader -> local PDF resolved
        val content = repo.resolveContentForReader(paper.id).getOrThrow()
        assertTrue(content is ResolvedPaperContent.LocalPdf)

        // 4. Translate to Spanish -> offline article returned
        val translated = repo.translatePaperToSpanish(paper.id).getOrThrow()
        assertEquals("es", translated.translatedTo)

        // 5. Mark Read -> updates recommendations
        repo.savePaperToLibrary(paper, ReadingStatus.READ)
        assertEquals(ReadingStatus.READ, repo.snapshotLibrary()[paper.id]?.status)

        // 6. Manual interests + dismiss recommendation contract
        val interests = repo.updateManualInterests(listOf("Marketing", "Psicología")).getOrThrow()
        assertEquals(2, interests.size)
        val afterDismiss = repo.dismissRecommendation(paper.id, "Marketing").getOrThrow()
        assertTrue(afterDismiss.none { it.topic == "Marketing" })

        // 7. Collections CRUD & membership contract
        val folder = repo.createCollection("Tesis Marketing", "Estudios clave", "#8B5CF6").getOrThrow()
        repo.setPaperInCollection(folder.id, paper.id, true)
        assertTrue(paper.id in repo.snapshotCollections().first { it.id == folder.id }.paperIds)
        repo.setPaperInCollection(folder.id, paper.id, false)
        assertTrue(paper.id !in repo.snapshotCollections().first { it.id == folder.id }.paperIds)
        repo.deleteCollection(folder.id)
        assertTrue(repo.snapshotCollections().isEmpty())

        // 8. Notes, highlights and page bookmarks contract
        val note = repo.createPaperNote(
            paperId = paper.id,
            kind = NoteKind.HIGHLIGHT,
            pageNumber = 2,
            quoteText = "Omnichannel attribution",
            body = "Clave para el capítulo 3",
            colorHex = "#A855F7"
        ).getOrThrow()
        assertEquals(1, repo.snapshotNotes(paper.id).size)
        repo.deletePaperNote(paper.id, note.id)
        assertTrue(repo.snapshotNotes(paper.id).isEmpty())

        // 9. Structured summary + glossary offline cache contract
        val sum = repo.generateSummary(paper.id, "es").getOrThrow()
        assertEquals(paper.id, sum.paperId)
        assertEquals(sum.objective, repo.getCachedSummary(paper.id, "es")?.objective)
    }

    private class InMemoryFakeRepository(private val samplePdf: File) : PaperRepository {
        private val papers = listOf(
            Paper(
                id = "W9001",
                title = "Omnichannel Marketing Attribution",
                authors = listOf("D. Rossi"),
                year = 2026,
                topic = "Marketing",
                format = PaperFormat.PDF,
                fieldTag = "Marketing",
                language = "en"
            )
        )
        private val library = MutableStateFlow<Map<String, LibraryItem>>(emptyMap())
        private val collectionsFlow = MutableStateFlow<List<PaperCollection>>(emptyList())
        private val notesFlow = MutableStateFlow<List<PaperNote>>(emptyList())

        fun snapshotLibrary(): Map<String, LibraryItem> = library.value
        fun snapshotCollections(): List<PaperCollection> = collectionsFlow.value
        fun snapshotNotes(paperId: String): List<PaperNote> = notesFlow.value.filter { it.paperId == paperId }

        override suspend fun fetchRecentPapers(topic: String?, limit: Int, cursor: String?) =
            Result.success(PaginatedPapers(items = papers, nextCursor = "2", cached = false))

        override suspend fun searchPapers(
            query: String,
            topic: String?,
            author: String?,
            yearFrom: Int?,
            format: PaperFormat?,
            limit: Int,
            cursor: String?
        ) = Result.success(
            PaginatedPapers(
                items = papers.filter { it.title.contains(query, ignoreCase = true) },
                nextCursor = "2",
                cached = false
            )
        )

        private val dismissedIds = mutableSetOf<String>()
        private var profile: List<TopicAffinity> = listOf(TopicAffinity("Marketing", 10.0, 100))

        override suspend fun fetchRecommendations(limit: Int) = Result.success(
            RecommendationsBundle(
                topicProfile = profile,
                items = papers
                    .filterNot { it.id in dismissedIds }
                    .map { RecommendationItem(it, 92, "Marketing", "Cruce Marketing + Psicología") }
            )
        )

        override suspend fun dismissRecommendation(
            paperId: String,
            topic: String?
        ): Result<List<TopicAffinity>> {
            dismissedIds.add(paperId)
            if (topic != null) {
                profile = profile.filterNot { it.topic.equals(topic, ignoreCase = true) }
            }
            return Result.success(profile)
        }

        override suspend fun updateManualInterests(topics: List<String>): Result<List<TopicAffinity>> {
            val pct = if (topics.isEmpty()) 0 else 100 / topics.size
            profile = topics.map { TopicAffinity(it, 20.0, pct) }
            return Result.success(profile)
        }

        override fun observeLibrary(status: ReadingStatus?): Flow<List<LibraryItem>> =
            library.map { map -> map.values.filter { status == null || it.status == status } }

        override fun observeLibraryMap(): Flow<Map<String, LibraryItem>> = library

        override suspend fun savePaperToLibrary(
            paper: Paper,
            status: ReadingStatus,
            progressPct: Int?,
            currentPage: Int?,
            totalPages: Int?,
            triggerOfflineDownload: Boolean
        ) {
            library.value = library.value + (
                paper.id to LibraryItem(
                    paper = paper,
                    status = status,
                    progressPct = progressPct ?: if (status == ReadingStatus.READ) 100 else 0,
                    currentPage = currentPage,
                    totalPages = totalPages,
                    offlineState = if (triggerOfflineDownload) OfflineState.READY_PDF else OfflineState.NONE,
                    localPdfPath = samplePdf.absolutePath,
                    downloadProgressPct = 100,
                    updatedAtEpochMs = System.currentTimeMillis()
                )
            )
        }

        override suspend fun removeFromLibrary(paperId: String) {
            library.value = library.value - paperId
        }

        override suspend fun recordPaperView(paper: Paper) = Unit
        override suspend fun enqueueOfflineDownload(paper: Paper, wifiOnly: Boolean) = Unit

        override suspend fun resolveContentForReader(paperId: String, forceExtract: Boolean) =
            Result.success(ResolvedPaperContent.LocalPdf(papers.first(), samplePdf.absolutePath))

        override suspend fun translatePaperToSpanish(paperId: String) =
            Result.success(
                ResolvedPaperContent.OfflineArticle(
                    paper = papers.first(),
                    displayTitle = "Atribución de Marketing Omnicanal",
                    abstractText = "Resumen traducido",
                    sections = listOf(ArticleSection("1. Introducción", "Contenido en español")),
                    sourceUrl = null,
                    isPartialFallback = false,
                    fromOfflineCache = false,
                    translatedTo = "es"
                )
            )

        override suspend fun getPdfPageIndex(paperId: String) =
            Result.success(
                PdfPageIndex(
                    paperId = paperId,
                    totalPages = 1,
                    pages = listOf(PdfPageText(1, "Omnichannel marketing attribution study")),
                    outline = listOf(PdfOutlineItem("1. Introduction", 1))
                )
            )

        private val summaries = mutableMapOf<String, PaperSummary>()

        override suspend fun getCachedSummary(paperId: String, lang: String): PaperSummary? =
            summaries["$paperId:$lang"]

        override suspend fun generateSummary(paperId: String, lang: String): Result<PaperSummary> {
            val s = PaperSummary(
                paperId = paperId,
                language = lang,
                objective = "Medir atribución omnicanal.",
                methodology = "Modelo bayesiano.",
                findings = "Mejora del 18% en precisión.",
                glossary = listOf(GlossaryTerm("Omnichannel", "Estrategia integrada."))
            )
            summaries["$paperId:$lang"] = s
            return Result.success(s)
        }

        override suspend fun clearReadOfflineCache(): Long = 0L
        override suspend fun computeOfflineCacheBytes(): Long = samplePdf.length()

        override fun observeCollections(): Flow<List<PaperCollection>> = collectionsFlow

        override suspend fun refreshCollections(): Result<List<PaperCollection>> =
            Result.success(collectionsFlow.value)

        override suspend fun createCollection(
            name: String,
            description: String?,
            colorHex: String?
        ): Result<PaperCollection> {
            val col = PaperCollection(
                id = "col_${collectionsFlow.value.size + 1}",
                name = name,
                description = description,
                colorHex = colorHex
            )
            collectionsFlow.value = collectionsFlow.value + col
            return Result.success(col)
        }

        override suspend fun deleteCollection(collectionId: String) {
            collectionsFlow.value = collectionsFlow.value.filterNot { it.id == collectionId }
        }

        override suspend fun setPaperInCollection(
            collectionId: String,
            paperId: String,
            included: Boolean
        ) {
            collectionsFlow.value = collectionsFlow.value.map { col ->
                if (col.id != collectionId) col
                else col.copy(paperIds = if (included) col.paperIds + paperId else col.paperIds - paperId)
            }
        }

        override fun observePaperNotes(paperId: String): Flow<List<PaperNote>> =
            notesFlow.map { list -> list.filter { it.paperId == paperId } }

        override suspend fun refreshPaperNotes(paperId: String): Result<List<PaperNote>> =
            Result.success(snapshotNotes(paperId))

        override suspend fun createPaperNote(
            paperId: String,
            kind: NoteKind,
            pageNumber: Int?,
            sectionHeading: String?,
            quoteText: String?,
            body: String?,
            colorHex: String?
        ): Result<PaperNote> {
            val n = PaperNote(
                id = "note_${notesFlow.value.size + 1}",
                paperId = paperId,
                kind = kind,
                pageNumber = pageNumber,
                sectionHeading = sectionHeading,
                quoteText = quoteText,
                body = body,
                colorHex = colorHex
            )
            notesFlow.value = notesFlow.value + n
            return Result.success(n)
        }

        override suspend fun deletePaperNote(paperId: String, noteId: String) {
            notesFlow.value = notesFlow.value.filterNot { it.id == noteId && it.paperId == paperId }
        }
    }
}
