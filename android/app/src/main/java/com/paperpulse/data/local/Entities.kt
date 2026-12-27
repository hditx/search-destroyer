package com.paperpulse.data.local

import androidx.room.Embedded
import androidx.room.Entity
import androidx.room.PrimaryKey
import androidx.room.Relation

@Entity(tableName = "papers")
data class PaperEntity(
    @PrimaryKey val id: String,
    val doi: String?,
    val title: String,
    val authorsJson: String,
    val year: Int,
    val publishedDate: String?,
    val topic: String,
    val topicsJson: String,
    val source: String,
    val format: String,
    val citations: Int,
    val abstractText: String?,
    val oaUrl: String?,
    val pdfUrl: String?,
    val landingUrl: String?,
    val language: String? = null,
    val fieldTag: String? = null,
    val secondaryFieldTag: String? = null,
    val cachedAtEpochMs: Long
)

@Entity(tableName = "library_items")
data class LibraryItemEntity(
    @PrimaryKey val paperId: String,
    val status: String,
    val progressPct: Int,
    val currentPage: Int?,
    val totalPages: Int?,
    val offlineState: String,
    val localPdfPath: String?,
    val downloadProgressPct: Int,
    val updatedAtEpochMs: Long
)

@Entity(tableName = "offline_articles")
data class OfflineArticleEntity(
    @PrimaryKey val paperId: String,
    val title: String,
    val authorsJson: String,
    val abstractText: String?,
    val sectionsJson: String,
    val sourceUrl: String?,
    val isPartialFallback: Boolean,
    val extractedAtEpochMs: Long
)

@Entity(tableName = "pending_sync_ops")
data class PendingSyncOpEntity(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val opType: String, // UPSERT_LIBRARY | DELETE_LIBRARY | RECORD_VIEW
    val paperId: String,
    val payloadJson: String,
    val createdAtEpochMs: Long
)

data class LibraryItemWithPaper(
    @Embedded val library: LibraryItemEntity,
    @Relation(
        parentColumn = "paperId",
        entityColumn = "id"
    )
    val paper: PaperEntity?
)

@Entity(tableName = "collections")
data class CollectionEntity(
    @PrimaryKey val id: String,
    val name: String,
    val description: String?,
    val colorHex: String?,
    val createdAtEpochMs: Long,
    val updatedAtEpochMs: Long
)

@Entity(
    tableName = "collection_papers",
    primaryKeys = ["collectionId", "paperId"]
)
data class CollectionPaperCrossRef(
    val collectionId: String,
    val paperId: String,
    val addedAtEpochMs: Long
)

data class CollectionWithPapers(
    @Embedded val collection: CollectionEntity,
    @Relation(
        parentColumn = "id",
        entityColumn = "collectionId"
    )
    val links: List<CollectionPaperCrossRef>
)

@Entity(tableName = "paper_notes")
data class PaperNoteEntity(
    @PrimaryKey val id: String,
    val paperId: String,
    val kind: String,
    val pageNumber: Int?,
    val sectionHeading: String?,
    val quoteText: String?,
    val body: String?,
    val colorHex: String?,
    val createdAtEpochMs: Long,
    val updatedAtEpochMs: Long
)

@Entity(tableName = "paper_summaries")
data class PaperSummaryEntity(
    @PrimaryKey val cacheKey: String,
    val paperId: String,
    val lang: String,
    val objective: String,
    val methodology: String,
    val findings: String,
    val limitations: String?,
    val glossaryJson: String,
    val provider: String,
    val generatedAtEpochMs: Long
)
