package com.paperpulse.domain.repository

import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.NoteKind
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
import kotlinx.coroutines.flow.Flow

interface PaperRepository {
    suspend fun fetchRecentPapers(
        topic: String? = null,
        limit: Int = 20,
        cursor: String? = null
    ): Result<PaginatedPapers>

    suspend fun searchPapers(
        query: String,
        topic: String? = null,
        author: String? = null,
        yearFrom: Int? = null,
        format: PaperFormat? = null,
        limit: Int = 20,
        cursor: String? = null
    ): Result<PaginatedPapers>

    suspend fun fetchRecommendations(limit: Int = 15): Result<RecommendationsBundle>

    suspend fun dismissRecommendation(
        paperId: String,
        topic: String? = null
    ): Result<List<TopicAffinity>>

    suspend fun updateManualInterests(topics: List<String>): Result<List<TopicAffinity>>

    fun observeLibrary(status: ReadingStatus? = null): Flow<List<LibraryItem>>

    fun observeLibraryMap(): Flow<Map<String, LibraryItem>>

    suspend fun savePaperToLibrary(
        paper: Paper,
        status: ReadingStatus,
        progressPct: Int? = null,
        currentPage: Int? = null,
        totalPages: Int? = null,
        triggerOfflineDownload: Boolean = true
    )

    suspend fun removeFromLibrary(paperId: String)

    suspend fun recordPaperView(paper: Paper)

    suspend fun enqueueOfflineDownload(paper: Paper, wifiOnly: Boolean)

    suspend fun resolveContentForReader(
        paperId: String,
        forceExtract: Boolean = false
    ): Result<ResolvedPaperContent>

    suspend fun translatePaperToSpanish(
        paperId: String
    ): Result<ResolvedPaperContent.OfflineArticle>

    suspend fun getPdfPageIndex(paperId: String): Result<PdfPageIndex>

    suspend fun getCachedSummary(paperId: String, lang: String = "es"): PaperSummary?

    suspend fun generateSummary(paperId: String, lang: String = "es"): Result<PaperSummary>

    suspend fun clearReadOfflineCache(): Long

    suspend fun computeOfflineCacheBytes(): Long

    fun observeCollections(): Flow<List<PaperCollection>>

    suspend fun refreshCollections(): Result<List<PaperCollection>>

    suspend fun createCollection(
        name: String,
        description: String? = null,
        colorHex: String? = null
    ): Result<PaperCollection>

    suspend fun deleteCollection(collectionId: String)

    suspend fun setPaperInCollection(
        collectionId: String,
        paperId: String,
        included: Boolean
    )

    fun observePaperNotes(paperId: String): Flow<List<PaperNote>>

    suspend fun refreshPaperNotes(paperId: String): Result<List<PaperNote>>

    suspend fun createPaperNote(
        paperId: String,
        kind: NoteKind,
        pageNumber: Int? = null,
        sectionHeading: String? = null,
        quoteText: String? = null,
        body: String? = null,
        colorHex: String? = null
    ): Result<PaperNote>

    suspend fun deletePaperNote(paperId: String, noteId: String)
}
