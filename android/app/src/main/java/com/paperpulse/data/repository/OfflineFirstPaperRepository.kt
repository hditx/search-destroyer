package com.paperpulse.data.repository

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.workDataOf
import com.paperpulse.data.local.CollectionEntity
import com.paperpulse.data.local.CollectionPaperCrossRef
import com.paperpulse.data.local.LibraryItemEntity
import com.paperpulse.data.local.LibraryItemWithPaper
import com.paperpulse.data.local.OfflineArticleEntity
import com.paperpulse.data.local.PaperEntity
import com.paperpulse.data.local.PaperNoteEntity
import com.paperpulse.data.local.PaperPulseDao
import com.paperpulse.data.local.PaperSummaryEntity
import com.paperpulse.data.local.PendingSyncOpEntity
import com.paperpulse.data.local.SettingsStore
import com.paperpulse.data.remote.CollectionPaperSyncDto
import com.paperpulse.data.remote.CreateCollectionDto
import com.paperpulse.data.remote.CreatePaperNoteDto
import com.paperpulse.data.remote.DeleteNoteSyncDto
import com.paperpulse.data.remote.DismissRecommendationDto
import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.data.remote.UpsertLibraryDto
import com.paperpulse.data.worker.OfflinePaperDownloadWorker
import com.paperpulse.data.worker.PendingSyncWorker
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
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.RecommendationsBundle
import com.paperpulse.domain.model.ResolvedPaperContent
import com.paperpulse.domain.model.TopicAffinity
import com.paperpulse.domain.repository.PaperRepository
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.util.UUID
import java.util.concurrent.TimeUnit

class OfflineFirstPaperRepository(
    private val context: Context,
    private val dao: PaperPulseDao,
    private val api: PaperPulseApi,
    private val settingsStore: SettingsStore
) : PaperRepository {

    private val json = Json { ignoreUnknownKeys = true }

    override suspend fun fetchRecentPapers(
        topic: String?,
        limit: Int,
        cursor: String?
    ): Result<PaginatedPapers> {
        return try {
            val remote = api.getRecentPapers(topic, limit, cursor)
            dao.upsertPapers(remote.items.map { it.toEntity() })
            Result.success(
                PaginatedPapers(
                    items = remote.items,
                    nextCursor = remote.nextCursor,
                    cached = remote.cached
                )
            )
        } catch (ex: Exception) {
            if (cursor != null) return Result.failure(ex)
            val cached = dao.getRecentCachedPapers(limit).map { it.toDomain() }
            if (cached.isNotEmpty()) {
                val filtered = if (topic.isNullOrBlank() || topic.equals("Todos", ignoreCase = true)) {
                    cached
                } else {
                    cached.filter { it.topic.contains(topic, ignoreCase = true) }
                }
                Result.success(PaginatedPapers(items = filtered, nextCursor = null, cached = true))
            } else {
                Result.failure(ex)
            }
        }
    }

    override suspend fun searchPapers(
        query: String,
        topic: String?,
        author: String?,
        yearFrom: Int?,
        format: PaperFormat?,
        limit: Int,
        cursor: String?
    ): Result<PaginatedPapers> = runCatching {
        val remote = api.searchPapers(query, topic, author, yearFrom, format, limit, cursor)
        dao.upsertPapers(remote.items.map { it.toEntity() })
        PaginatedPapers(
            items = remote.items,
            nextCursor = remote.nextCursor,
            cached = remote.cached
        )
    }

    override suspend fun fetchRecommendations(limit: Int): Result<RecommendationsBundle> = runCatching {
        val bundle = api.getRecommendations(limit)
        dao.upsertPapers(bundle.items.map { it.paper.toEntity() })
        bundle
    }

    override suspend fun dismissRecommendation(
        paperId: String,
        topic: String?
    ): Result<List<TopicAffinity>> {
        return try {
            Result.success(api.dismissRecommendation(paperId = paperId, topic = topic))
        } catch (ex: Exception) {
            val payload = json.encodeToString(
                DismissRecommendationDto(paperId = paperId, topic = topic, reason = "less_topic")
            )
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_DISMISS_REC,
                    paperId = paperId,
                    payloadJson = payload,
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
            Result.failure(ex)
        }
    }

    override suspend fun updateManualInterests(topics: List<String>): Result<List<TopicAffinity>> =
        runCatching { api.setManualInterests(topics) }

    override fun observeLibrary(status: ReadingStatus?): Flow<List<LibraryItem>> {
        val flow = if (status == null) {
            dao.observeAllLibraryItems()
        } else {
            dao.observeLibraryItemsByStatus(status.apiValue)
        }
        return flow.map { list -> list.mapNotNull { it.toDomainOrNull() } }
    }

    override fun observeLibraryMap(): Flow<Map<String, LibraryItem>> {
        return observeLibrary(null).map { items -> items.associateBy { it.paper.id } }
    }

    override suspend fun savePaperToLibrary(
        paper: Paper,
        status: ReadingStatus,
        progressPct: Int?,
        currentPage: Int?,
        totalPages: Int?,
        triggerOfflineDownload: Boolean
    ) {
        dao.upsertPaper(paper.toEntity())
        val existing = dao.getLibraryItem(paper.id)
        val computedProgress = when (status) {
            ReadingStatus.READ -> 100
            ReadingStatus.TO_READ -> progressPct ?: existing?.progressPct ?: 0
            ReadingStatus.READING -> progressPct ?: existing?.progressPct ?: 15
        }.coerceIn(0, 100)

        val settings = settingsStore.current()
        val shouldQueueDownload = triggerOfflineDownload &&
            settings.autoDownloadOnSave &&
            (existing == null || existing.offlineState == OfflineState.NONE.name || existing.offlineState == OfflineState.FAILED.name)

        val nextOfflineState = if (shouldQueueDownload) {
            OfflineState.QUEUED.name
        } else {
            existing?.offlineState ?: OfflineState.NONE.name
        }

        dao.upsertLibraryItem(
            LibraryItemEntity(
                paperId = paper.id,
                status = status.apiValue,
                progressPct = computedProgress,
                currentPage = currentPage ?: existing?.currentPage,
                totalPages = totalPages ?: existing?.totalPages,
                offlineState = nextOfflineState,
                localPdfPath = existing?.localPdfPath,
                downloadProgressPct = existing?.downloadProgressPct ?: 0,
                updatedAtEpochMs = System.currentTimeMillis()
            )
        )

        if (shouldQueueDownload) {
            enqueueOfflineDownload(paper, settings.wifiOnlyDownloads)
        }

        // Sync mutation to Rust backend, or queue for PendingSyncWorker if offline
        try {
            api.upsertLibrary(paper.id, status, computedProgress, currentPage, totalPages)
        } catch (_: Exception) {
            val payload = json.encodeToString(
                UpsertLibraryDto(status.apiValue, computedProgress, currentPage, totalPages)
            )
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_UPSERT_LIBRARY,
                    paperId = paper.id,
                    payloadJson = payload,
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
        }
    }

    override suspend fun removeFromLibrary(paperId: String) {
        val existing = dao.getLibraryItem(paperId)
        existing?.localPdfPath?.let { path -> File(path).delete() }
        dao.deleteOfflineArticle(paperId)
        dao.deleteLibraryItem(paperId)

        try {
            api.deleteLibrary(paperId)
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_DELETE_LIBRARY,
                    paperId = paperId,
                    payloadJson = "{}",
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
        }
    }

    override suspend fun recordPaperView(paper: Paper) {
        dao.upsertPaper(paper.toEntity())
        try {
            api.recordInteraction(paper.id, "view")
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_RECORD_VIEW,
                    paperId = paper.id,
                    payloadJson = "{}",
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
        }
    }

    override suspend fun enqueueOfflineDownload(paper: Paper, wifiOnly: Boolean) {
        dao.upsertPaper(paper.toEntity())
        val existing = dao.getLibraryItem(paper.id)
        if (existing == null) {
            dao.upsertLibraryItem(
                LibraryItemEntity(
                    paperId = paper.id,
                    status = ReadingStatus.TO_READ.apiValue,
                    progressPct = 0,
                    currentPage = null,
                    totalPages = null,
                    offlineState = OfflineState.QUEUED.name,
                    localPdfPath = null,
                    downloadProgressPct = 0,
                    updatedAtEpochMs = System.currentTimeMillis()
                )
            )
        } else {
            dao.updateOfflineStatus(paper.id, OfflineState.QUEUED.name, 0, existing.localPdfPath)
        }

        val constraints = Constraints.Builder()
            .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
            .build()

        val request = OneTimeWorkRequestBuilder<OfflinePaperDownloadWorker>()
            .setConstraints(constraints)
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.SECONDS)
            .setInputData(workDataOf(OfflinePaperDownloadWorker.KEY_PAPER_ID to paper.id))
            .build()

        WorkManager.getInstance(context).enqueueUniqueWork(
            OfflinePaperDownloadWorker.uniqueWorkName(paper.id),
            ExistingWorkPolicy.KEEP,
            request
        )
    }

    override suspend fun resolveContentForReader(
        paperId: String,
        forceExtract: Boolean
    ): Result<ResolvedPaperContent> {
        val localPaper = dao.getPaper(paperId)?.toDomain()
            ?: return Result.failure(IllegalStateException("Paper no encontrado localmente"))

        // 1. Offline-first check: Local PDF file already downloaded and verified valid?
        val libEntry = dao.getLibraryItem(paperId)
        val localPdfPath = libEntry?.localPdfPath
        if (!forceExtract && !localPdfPath.isNullOrBlank() && PaperPulseApi.isValidPdfFile(File(localPdfPath))) {
            return Result.success(ResolvedPaperContent.LocalPdf(localPaper, localPdfPath))
        }

        // 2. Offline-first check: Extracted structured article already in Room?
        val offlineArticle = dao.getOfflineArticle(paperId)
        if (!forceExtract && offlineArticle != null) {
            val sections = runCatching {
                json.decodeFromString<List<ArticleSection>>(offlineArticle.sectionsJson)
            }.getOrDefault(emptyList())
            return Result.success(
                ResolvedPaperContent.OfflineArticle(
                    paper = localPaper,
                    abstractText = offlineArticle.abstractText,
                    sections = sections,
                    sourceUrl = offlineArticle.sourceUrl,
                    isPartialFallback = offlineArticle.isPartialFallback,
                    fromOfflineCache = true
                )
            )
        }

        // 3. Online fetch from Rust backend
        return try {
            val remote = api.resolveContent(paperId, forceExtract)
            if (remote.kind == "pdf" && !remote.pdfEndpoint.isNullOrBlank()) {
                // Download right away into local offline cache so PdfRenderer can open it smoothly
                val targetFile = SecurityUtils.safeOfflinePdfFile(
                    File(context.filesDir, "offline_papers"),
                    paperId
                )
                api.downloadPdfResumable(remote.pdfEndpoint, targetFile) {}
                if (libEntry != null) {
                    dao.updateOfflineStatus(paperId, OfflineState.READY_PDF.name, 100, targetFile.absolutePath)
                }
                Result.success(ResolvedPaperContent.LocalPdf(localPaper, targetFile.absolutePath))
            } else {
                val sections = remote.sections.ifEmpty {
                    listOf(
                        ArticleSection(
                            heading = "Resumen",
                            body = remote.abstractText ?: localPaper.abstractText ?: "Sin contenido disponible."
                        )
                    )
                }
                dao.upsertOfflineArticle(
                    OfflineArticleEntity(
                        paperId = paperId,
                        title = remote.title ?: localPaper.title,
                        authorsJson = json.encodeToString(remote.authors.ifEmpty { localPaper.authors }),
                        abstractText = remote.abstractText ?: localPaper.abstractText,
                        sectionsJson = json.encodeToString(sections),
                        sourceUrl = remote.sourceUrl ?: localPaper.oaUrl,
                        isPartialFallback = remote.isPartialFallback,
                        extractedAtEpochMs = System.currentTimeMillis()
                    )
                )
                if (libEntry != null) {
                    val state = if (remote.isPartialFallback) OfflineState.PARTIAL_OFFLINE else OfflineState.READY_ARTICLE
                    dao.updateOfflineStatus(paperId, state.name, 100, null)
                }
                Result.success(
                    ResolvedPaperContent.OfflineArticle(
                        paper = localPaper,
                        abstractText = remote.abstractText ?: localPaper.abstractText,
                        sections = sections,
                        sourceUrl = remote.sourceUrl ?: localPaper.oaUrl,
                        isPartialFallback = remote.isPartialFallback,
                        fromOfflineCache = false
                    )
                )
            }
        } catch (_: Exception) {
            // Final offline fallback: show cached abstract even when offline and not previously downloaded
            Result.success(
                ResolvedPaperContent.OfflineArticle(
                    paper = localPaper,
                    abstractText = localPaper.abstractText,
                    sections = listOf(
                        ArticleSection(
                            heading = "Sin conexión — Resumen en caché",
                            body = localPaper.abstractText
                                ?: "Este paper aún no fue descargado para lectura offline. Conéctate para descargarlo en segundo plano."
                        )
                    ),
                    sourceUrl = localPaper.oaUrl ?: localPaper.landingUrl,
                    isPartialFallback = true,
                    fromOfflineCache = true
                )
            )
        }
    }

    override suspend fun translatePaperToSpanish(
        paperId: String
    ): Result<ResolvedPaperContent.OfflineArticle> {
        val localPaper = dao.getPaper(paperId)?.toDomain()
            ?: return Result.failure(IllegalStateException("Paper no encontrado localmente"))

        val cacheKey = "$paperId:es"
        val cached = dao.getOfflineArticle(cacheKey)
        if (cached != null) {
            val sections = runCatching {
                json.decodeFromString<List<ArticleSection>>(cached.sectionsJson)
            }.getOrDefault(emptyList())
            return Result.success(
                ResolvedPaperContent.OfflineArticle(
                    paper = localPaper,
                    displayTitle = cached.title,
                    abstractText = cached.abstractText,
                    sections = sections,
                    sourceUrl = cached.sourceUrl,
                    isPartialFallback = cached.isPartialFallback,
                    fromOfflineCache = true,
                    translatedTo = "es"
                )
            )
        }

        return runCatching {
            val remote = api.translatePaper(paperId, "es")
            val sections = remote.sections.ifEmpty {
                listOf(
                    ArticleSection(
                        heading = "Resumen traducido",
                        body = remote.abstractText ?: localPaper.abstractText ?: "Sin texto para traducir."
                    )
                )
            }
            val translatedTitle = remote.title ?: localPaper.title
            dao.upsertOfflineArticle(
                OfflineArticleEntity(
                    paperId = cacheKey,
                    title = translatedTitle,
                    authorsJson = json.encodeToString(remote.authors.ifEmpty { localPaper.authors }),
                    abstractText = remote.abstractText,
                    sectionsJson = json.encodeToString(sections),
                    sourceUrl = remote.sourceUrl ?: localPaper.oaUrl,
                    isPartialFallback = remote.isPartialFallback,
                    extractedAtEpochMs = System.currentTimeMillis()
                )
            )
            ResolvedPaperContent.OfflineArticle(
                paper = localPaper,
                displayTitle = translatedTitle,
                abstractText = remote.abstractText,
                sections = sections,
                sourceUrl = remote.sourceUrl ?: localPaper.oaUrl,
                isPartialFallback = remote.isPartialFallback,
                fromOfflineCache = false,
                translatedTo = "es"
            )
        }
    }

    override suspend fun getPdfPageIndex(paperId: String): Result<PdfPageIndex> {
        val cacheKey = "$paperId:pages"
        val cached = dao.getOfflineArticle(cacheKey)
        if (cached != null) {
            val parsed = runCatching {
                json.decodeFromString<PdfPageIndex>(cached.sectionsJson)
            }.getOrNull()
            if (parsed != null) return Result.success(parsed)
        }

        return runCatching {
            val remote = api.getPdfPageIndex(paperId)
            dao.upsertOfflineArticle(
                OfflineArticleEntity(
                    paperId = cacheKey,
                    title = "PDF Page Index",
                    authorsJson = "[]",
                    abstractText = null,
                    sectionsJson = json.encodeToString(remote),
                    sourceUrl = null,
                    isPartialFallback = false,
                    extractedAtEpochMs = System.currentTimeMillis()
                )
            )
            remote
        }
    }

    override suspend fun getCachedSummary(paperId: String, lang: String): PaperSummary? {
        val entity = dao.getPaperSummary("$paperId:$lang") ?: return null
        return entity.toDomain()
    }

    override suspend fun generateSummary(paperId: String, lang: String): Result<PaperSummary> {
        val cacheKey = "$paperId:$lang"
        dao.getPaperSummary(cacheKey)?.let { cached ->
            return Result.success(cached.toDomain())
        }

        return runCatching {
            val remote = api.summarizePaper(paperId, lang)
            dao.upsertPaperSummary(
                PaperSummaryEntity(
                    cacheKey = cacheKey,
                    paperId = paperId,
                    lang = lang,
                    objective = remote.objective,
                    methodology = remote.methodology,
                    findings = remote.findings,
                    limitations = remote.limitations,
                    glossaryJson = json.encodeToString(remote.glossary),
                    provider = remote.provider,
                    generatedAtEpochMs = System.currentTimeMillis()
                )
            )
            remote
        }
    }

    private fun PaperSummaryEntity.toDomain(): PaperSummary = PaperSummary(
        paperId = paperId,
        language = lang,
        objective = objective,
        methodology = methodology,
        findings = findings,
        limitations = limitations,
        glossary = runCatching { json.decodeFromString<List<GlossaryTerm>>(glossaryJson) }
            .getOrDefault(emptyList()),
        provider = provider
    )

    override suspend fun clearReadOfflineCache(): Long {
        var freed = 0L
        val readItems = dao.getReadLibraryItems()
        for (item in readItems) {
            item.localPdfPath?.let { path ->
                val f = File(path)
                if (f.exists()) {
                    freed += f.length()
                    f.delete()
                }
            }
            dao.deleteOfflineArticle(item.paperId)
            dao.updateOfflineStatus(item.paperId, OfflineState.NONE.name, 0, null)
        }
        return freed
    }

    override suspend fun computeOfflineCacheBytes(): Long {
        val dir = File(context.filesDir, "offline_papers")
        if (!dir.exists()) return 0L
        return dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
    }

    override fun observeCollections(): Flow<List<PaperCollection>> {
        return dao.observeCollectionsWithPapers().map { list ->
            list.map { item ->
                PaperCollection(
                    id = item.collection.id,
                    name = item.collection.name,
                    description = item.collection.description,
                    colorHex = item.collection.colorHex,
                    paperIds = item.links.map { it.paperId }.toSet(),
                    updatedAtEpochMs = item.collection.updatedAtEpochMs
                )
            }
        }
    }

    override suspend fun refreshCollections(): Result<List<PaperCollection>> = runCatching {
        val remote = api.listCollections()
        val now = System.currentTimeMillis()
        dao.upsertCollections(
            remote.map { dto ->
                CollectionEntity(
                    id = dto.id,
                    name = dto.name,
                    description = dto.description,
                    colorHex = dto.colorHex,
                    createdAtEpochMs = now,
                    updatedAtEpochMs = now
                )
            }
        )
        for (dto in remote) {
            dao.deleteAllPapersForCollection(dto.id)
            if (dto.paperIds.isNotEmpty()) {
                dao.insertCollectionPapers(
                    dto.paperIds.map { pid ->
                        CollectionPaperCrossRef(
                            collectionId = dto.id,
                            paperId = pid,
                            addedAtEpochMs = now
                        )
                    }
                )
            }
        }
        remote.map { dto ->
            PaperCollection(
                id = dto.id,
                name = dto.name,
                description = dto.description,
                colorHex = dto.colorHex,
                paperIds = dto.paperIds.toSet(),
                updatedAtEpochMs = now
            )
        }
    }

    override suspend fun createCollection(
        name: String,
        description: String?,
        colorHex: String?
    ): Result<PaperCollection> {
        val cleanName = name.trim().take(80)
        if (cleanName.isEmpty()) {
            return Result.failure(IllegalArgumentException("El nombre de la carpeta no puede estar vacío"))
        }
        val cleanDesc = description?.trim()?.take(240)?.takeIf { it.isNotEmpty() }
        val localId = "col_${UUID.randomUUID().toString().replace("-", "")}"
        val now = System.currentTimeMillis()
        dao.upsertCollection(
            CollectionEntity(
                id = localId,
                name = cleanName,
                description = cleanDesc,
                colorHex = colorHex,
                createdAtEpochMs = now,
                updatedAtEpochMs = now
            )
        )
        val created = PaperCollection(
            id = localId,
            name = cleanName,
            description = cleanDesc,
            colorHex = colorHex,
            paperIds = emptySet(),
            updatedAtEpochMs = now
        )
        try {
            api.createCollection(id = localId, name = cleanName, description = cleanDesc, colorHex = colorHex)
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_CREATE_COLLECTION,
                    paperId = localId,
                    payloadJson = json.encodeToString(
                        CreateCollectionDto(id = localId, name = cleanName, description = cleanDesc, colorHex = colorHex)
                    ),
                    createdAtEpochMs = now
                )
            )
            schedulePendingSync()
        }
        return Result.success(created)
    }

    override suspend fun deleteCollection(collectionId: String) {
        dao.deleteAllPapersForCollection(collectionId)
        dao.deleteCollection(collectionId)
        try {
            api.deleteCollection(collectionId)
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_DELETE_COLLECTION,
                    paperId = collectionId,
                    payloadJson = "{}",
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
        }
    }

    override suspend fun setPaperInCollection(
        collectionId: String,
        paperId: String,
        included: Boolean
    ) {
        val now = System.currentTimeMillis()
        if (included) {
            dao.insertCollectionPaper(
                CollectionPaperCrossRef(
                    collectionId = collectionId,
                    paperId = paperId,
                    addedAtEpochMs = now
                )
            )
            try {
                api.addPaperToCollection(collectionId, paperId)
            } catch (_: Exception) {
                dao.insertPendingSyncOp(
                    PendingSyncOpEntity(
                        opType = PendingSyncWorker.OP_ADD_COLLECTION_PAPER,
                        paperId = paperId,
                        payloadJson = json.encodeToString(CollectionPaperSyncDto(collectionId, paperId)),
                        createdAtEpochMs = now
                    )
                )
                schedulePendingSync()
            }
        } else {
            dao.deleteCollectionPaper(collectionId, paperId)
            try {
                api.removePaperFromCollection(collectionId, paperId)
            } catch (_: Exception) {
                dao.insertPendingSyncOp(
                    PendingSyncOpEntity(
                        opType = PendingSyncWorker.OP_REMOVE_COLLECTION_PAPER,
                        paperId = paperId,
                        payloadJson = json.encodeToString(CollectionPaperSyncDto(collectionId, paperId)),
                        createdAtEpochMs = now
                    )
                )
                schedulePendingSync()
            }
        }
    }

    override fun observePaperNotes(paperId: String): Flow<List<PaperNote>> {
        return dao.observePaperNotes(paperId).map { list ->
            list.map { it.toDomain() }
        }
    }

    override suspend fun refreshPaperNotes(paperId: String): Result<List<PaperNote>> = runCatching {
        val remote = api.listPaperNotes(paperId)
        val now = System.currentTimeMillis()
        val entities = remote.map { dto ->
            PaperNoteEntity(
                id = dto.id,
                paperId = dto.paperId,
                kind = dto.kind,
                pageNumber = dto.pageNumber,
                sectionHeading = dto.sectionHeading,
                quoteText = dto.quoteText,
                body = dto.body,
                colorHex = dto.colorHex,
                createdAtEpochMs = now,
                updatedAtEpochMs = now
            )
        }
        dao.upsertPaperNotes(entities)
        entities.map { it.toDomain() }
    }

    override suspend fun createPaperNote(
        paperId: String,
        kind: NoteKind,
        pageNumber: Int?,
        sectionHeading: String?,
        quoteText: String?,
        body: String?,
        colorHex: String?
    ): Result<PaperNote> {
        val cleanBody = body?.trim()?.take(4000)?.takeIf { it.isNotEmpty() }
        val cleanQuote = quoteText?.trim()?.take(1200)?.takeIf { it.isNotEmpty() }
        val cleanSection = sectionHeading?.trim()?.take(160)?.takeIf { it.isNotEmpty() }
        val noteId = "note_${UUID.randomUUID().toString().replace("-", "")}"
        val now = System.currentTimeMillis()

        val entity = PaperNoteEntity(
            id = noteId,
            paperId = paperId,
            kind = kind.apiValue,
            pageNumber = pageNumber,
            sectionHeading = cleanSection,
            quoteText = cleanQuote,
            body = cleanBody,
            colorHex = colorHex,
            createdAtEpochMs = now,
            updatedAtEpochMs = now
        )
        dao.upsertPaperNote(entity)

        val dto = CreatePaperNoteDto(
            id = noteId,
            kind = kind.apiValue,
            pageNumber = pageNumber,
            sectionHeading = cleanSection,
            quoteText = cleanQuote,
            body = cleanBody,
            colorHex = colorHex
        )
        try {
            api.createPaperNote(paperId, dto)
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_CREATE_NOTE,
                    paperId = paperId,
                    payloadJson = json.encodeToString(dto),
                    createdAtEpochMs = now
                )
            )
            schedulePendingSync()
        }
        return Result.success(entity.toDomain())
    }

    override suspend fun deletePaperNote(paperId: String, noteId: String) {
        dao.deletePaperNote(paperId, noteId)
        try {
            api.deletePaperNote(paperId, noteId)
        } catch (_: Exception) {
            dao.insertPendingSyncOp(
                PendingSyncOpEntity(
                    opType = PendingSyncWorker.OP_DELETE_NOTE,
                    paperId = paperId,
                    payloadJson = json.encodeToString(DeleteNoteSyncDto(paperId, noteId)),
                    createdAtEpochMs = System.currentTimeMillis()
                )
            )
            schedulePendingSync()
        }
    }

    private fun PaperNoteEntity.toDomain(): PaperNote = PaperNote(
        id = id,
        paperId = paperId,
        kind = NoteKind.fromApi(kind),
        pageNumber = pageNumber,
        sectionHeading = sectionHeading,
        quoteText = quoteText,
        body = body,
        colorHex = colorHex,
        createdAtEpochMs = createdAtEpochMs,
        updatedAtEpochMs = updatedAtEpochMs
    )

    private fun schedulePendingSync() {
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build()
        val req = OneTimeWorkRequestBuilder<PendingSyncWorker>()
            .setConstraints(constraints)
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(
            PendingSyncWorker.UNIQUE_WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            req
        )
    }

    private fun Paper.toEntity(): PaperEntity = PaperEntity(
        id = id,
        doi = doi,
        title = title,
        authorsJson = json.encodeToString(authors),
        year = year,
        publishedDate = publishedDate,
        topic = topic,
        topicsJson = json.encodeToString(topics),
        source = source,
        format = if (format == PaperFormat.PDF) "pdf" else "html",
        citations = citations,
        abstractText = abstractText,
        oaUrl = oaUrl,
        pdfUrl = pdfUrl,
        landingUrl = landingUrl,
        language = language,
        fieldTag = fieldTag,
        secondaryFieldTag = secondaryFieldTag,
        cachedAtEpochMs = System.currentTimeMillis()
    )

    private fun PaperEntity.toDomain(): Paper = Paper(
        id = id,
        doi = doi,
        title = title,
        authors = runCatching { json.decodeFromString<List<String>>(authorsJson) }.getOrDefault(emptyList()),
        year = year,
        publishedDate = publishedDate,
        topic = topic,
        topics = runCatching { json.decodeFromString<List<String>>(topicsJson) }.getOrDefault(emptyList()),
        source = source,
        format = if (format == "pdf") PaperFormat.PDF else PaperFormat.HTML,
        citations = citations,
        abstractText = abstractText,
        oaUrl = oaUrl,
        pdfUrl = pdfUrl,
        landingUrl = landingUrl,
        language = language,
        fieldTag = fieldTag,
        secondaryFieldTag = secondaryFieldTag
    )

    private fun LibraryItemWithPaper.toDomainOrNull(): LibraryItem? {
        val p = paper?.toDomain() ?: return null
        return LibraryItem(
            paper = p,
            status = ReadingStatus.fromApi(library.status),
            progressPct = library.progressPct,
            currentPage = library.currentPage,
            totalPages = library.totalPages,
            offlineState = runCatching { OfflineState.valueOf(library.offlineState) }.getOrDefault(OfflineState.NONE),
            localPdfPath = library.localPdfPath,
            downloadProgressPct = library.downloadProgressPct,
            updatedAtEpochMs = library.updatedAtEpochMs
        )
    }
}
