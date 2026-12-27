package com.paperpulse.data.local

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

@Database(
    entities = [
        PaperEntity::class,
        LibraryItemEntity::class,
        OfflineArticleEntity::class,
        PendingSyncOpEntity::class,
        CollectionEntity::class,
        CollectionPaperCrossRef::class,
        PaperNoteEntity::class,
        PaperSummaryEntity::class
    ],
    version = 7,
    exportSchema = false
)
abstract class PaperPulseDatabase : RoomDatabase() {
    abstract fun dao(): PaperPulseDao

    companion object {
        @Volatile
        private var INSTANCE: PaperPulseDatabase? = null

        private val MIGRATION_1_2 = object : Migration(1, 2) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL("ALTER TABLE papers ADD COLUMN language TEXT")
            }
        }

        private val MIGRATION_2_3 = object : Migration(2, 3) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL("ALTER TABLE papers ADD COLUMN fieldTag TEXT")
            }
        }

        private val MIGRATION_3_4 = object : Migration(3, 4) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL("ALTER TABLE papers ADD COLUMN secondaryFieldTag TEXT")
            }
        }

        private val MIGRATION_4_5 = object : Migration(4, 5) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS collections (
                        id TEXT NOT NULL PRIMARY KEY,
                        name TEXT NOT NULL,
                        description TEXT,
                        colorHex TEXT,
                        createdAtEpochMs INTEGER NOT NULL,
                        updatedAtEpochMs INTEGER NOT NULL
                    )
                    """.trimIndent()
                )
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS collection_papers (
                        collectionId TEXT NOT NULL,
                        paperId TEXT NOT NULL,
                        addedAtEpochMs INTEGER NOT NULL,
                        PRIMARY KEY(collectionId, paperId)
                    )
                    """.trimIndent()
                )
            }
        }

        private val MIGRATION_5_6 = object : Migration(5, 6) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS paper_notes (
                        id TEXT NOT NULL PRIMARY KEY,
                        paperId TEXT NOT NULL,
                        kind TEXT NOT NULL,
                        pageNumber INTEGER,
                        sectionHeading TEXT,
                        quoteText TEXT,
                        body TEXT,
                        colorHex TEXT,
                        createdAtEpochMs INTEGER NOT NULL,
                        updatedAtEpochMs INTEGER NOT NULL
                    )
                    """.trimIndent()
                )
            }
        }

        private val MIGRATION_6_7 = object : Migration(6, 7) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL(
                    """
                    CREATE TABLE IF NOT EXISTS paper_summaries (
                        cacheKey TEXT NOT NULL PRIMARY KEY,
                        paperId TEXT NOT NULL,
                        lang TEXT NOT NULL,
                        objective TEXT NOT NULL,
                        methodology TEXT NOT NULL,
                        findings TEXT NOT NULL,
                        limitations TEXT,
                        glossaryJson TEXT NOT NULL,
                        provider TEXT NOT NULL,
                        generatedAtEpochMs INTEGER NOT NULL
                    )
                    """.trimIndent()
                )
            }
        }

        fun getInstance(context: Context): PaperPulseDatabase {
            return INSTANCE ?: synchronized(this) {
                INSTANCE ?: Room.databaseBuilder(
                    context.applicationContext,
                    PaperPulseDatabase::class.java,
                    "paperpulse_offline.db"
                )
                    .addMigrations(
                        MIGRATION_1_2,
                        MIGRATION_2_3,
                        MIGRATION_3_4,
                        MIGRATION_4_5,
                        MIGRATION_5_6,
                        MIGRATION_6_7
                    )
                    .build()
                    .also { INSTANCE = it }
            }
        }
    }
}
