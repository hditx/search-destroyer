package com.paperpulse.data.local

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.Transaction
import kotlinx.coroutines.flow.Flow

@Dao
interface PaperPulseDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPaper(paper: PaperEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPapers(papers: List<PaperEntity>)

    @Query("SELECT * FROM papers WHERE id = :paperId")
    suspend fun getPaper(paperId: String): PaperEntity?

    @Query("SELECT * FROM papers ORDER BY cachedAtEpochMs DESC LIMIT :limit")
    suspend fun getRecentCachedPapers(limit: Int): List<PaperEntity>

    @Transaction
    @Query("SELECT * FROM library_items ORDER BY updatedAtEpochMs DESC")
    fun observeAllLibraryItems(): Flow<List<LibraryItemWithPaper>>

    @Transaction
    @Query("SELECT * FROM library_items WHERE status = :status ORDER BY updatedAtEpochMs DESC")
    fun observeLibraryItemsByStatus(status: String): Flow<List<LibraryItemWithPaper>>

    @Query("SELECT * FROM library_items WHERE paperId = :paperId")
    suspend fun getLibraryItem(paperId: String): LibraryItemEntity?

    @Query("SELECT * FROM library_items WHERE status = 'read'")
    suspend fun getReadLibraryItems(): List<LibraryItemEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertLibraryItem(item: LibraryItemEntity)

    @Query("DELETE FROM library_items WHERE paperId = :paperId")
    suspend fun deleteLibraryItem(paperId: String)

    @Query(
        "UPDATE library_items SET offlineState = :state, downloadProgressPct = :progress, localPdfPath = :localPath WHERE paperId = :paperId"
    )
    suspend fun updateOfflineStatus(
        paperId: String,
        state: String,
        progress: Int,
        localPath: String?
    )

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertOfflineArticle(article: OfflineArticleEntity)

    @Query("SELECT * FROM offline_articles WHERE paperId = :paperId")
    suspend fun getOfflineArticle(paperId: String): OfflineArticleEntity?

    @Query("DELETE FROM offline_articles WHERE paperId = :paperId")
    suspend fun deleteOfflineArticle(paperId: String)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertPendingSyncOp(op: PendingSyncOpEntity)

    @Query("SELECT * FROM pending_sync_ops ORDER BY id ASC")
    suspend fun getPendingSyncOps(): List<PendingSyncOpEntity>

    @Query("DELETE FROM pending_sync_ops WHERE id = :id")
    suspend fun deletePendingSyncOp(id: Long)

    @Transaction
    @Query("SELECT * FROM collections ORDER BY updatedAtEpochMs DESC")
    fun observeCollectionsWithPapers(): Flow<List<CollectionWithPapers>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertCollection(collection: CollectionEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertCollections(collections: List<CollectionEntity>)

    @Query("DELETE FROM collections WHERE id = :collectionId")
    suspend fun deleteCollection(collectionId: String)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertCollectionPaper(link: CollectionPaperCrossRef)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertCollectionPapers(links: List<CollectionPaperCrossRef>)

    @Query("DELETE FROM collection_papers WHERE collectionId = :collectionId AND paperId = :paperId")
    suspend fun deleteCollectionPaper(collectionId: String, paperId: String)

    @Query("DELETE FROM collection_papers WHERE collectionId = :collectionId")
    suspend fun deleteAllPapersForCollection(collectionId: String)

    @Query(
        "SELECT * FROM paper_notes WHERE paperId = :paperId ORDER BY COALESCE(pageNumber, 999999) ASC, createdAtEpochMs DESC"
    )
    fun observePaperNotes(paperId: String): Flow<List<PaperNoteEntity>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPaperNote(note: PaperNoteEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPaperNotes(notes: List<PaperNoteEntity>)

    @Query("DELETE FROM paper_notes WHERE id = :noteId AND paperId = :paperId")
    suspend fun deletePaperNote(paperId: String, noteId: String)

    @Query("SELECT * FROM paper_summaries WHERE cacheKey = :cacheKey")
    suspend fun getPaperSummary(cacheKey: String): PaperSummaryEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPaperSummary(summary: PaperSummaryEntity)
}
