package com.paperpulse.data.worker

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import com.paperpulse.BuildConfig
import com.paperpulse.data.local.AuthTokenStore
import com.paperpulse.data.local.PaperPulseDatabase
import com.paperpulse.data.local.SettingsStore
import com.paperpulse.data.remote.CollectionPaperSyncDto
import com.paperpulse.data.remote.CreateCollectionDto
import com.paperpulse.data.remote.CreatePaperNoteDto
import com.paperpulse.data.remote.DeleteNoteSyncDto
import com.paperpulse.data.remote.DismissRecommendationDto
import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.data.remote.UpsertLibraryDto
import com.paperpulse.domain.model.ReadingStatus
import kotlinx.serialization.json.Json

/**
 * Flushes reading status/progress mutations made while offline back to the Rust backend.
 */
class PendingSyncWorker(
    appContext: Context,
    params: WorkerParameters
) : CoroutineWorker(appContext, params) {

    private val json = Json { ignoreUnknownKeys = true }

    override suspend fun doWork(): Result {
        val db = PaperPulseDatabase.getInstance(applicationContext)
        val dao = db.dao()
        val settingsStore = SettingsStore(applicationContext)
        val authTokenStore = AuthTokenStore(applicationContext)
        val api = PaperPulseApi(
            baseUrlProvider = { settingsStore.current().backendBaseUrl },
            accessTokenProvider = { authTokenStore.current()?.accessToken },
            devUserIdProvider = {
                if (BuildConfig.DEV_BYPASS_AUTH) settingsStore.current().devUserId else null
            }
        )

        val ops = dao.getPendingSyncOps()
        for (op in ops) {
            try {
                when (op.opType) {
                    OP_UPSERT_LIBRARY -> {
                        val dto = json.decodeFromString<UpsertLibraryDto>(op.payloadJson)
                        api.upsertLibrary(
                            paperId = op.paperId,
                            status = ReadingStatus.fromApi(dto.status),
                            progressPct = dto.progressPct,
                            currentPage = dto.currentPage,
                            totalPages = dto.totalPages
                        )
                    }
                    OP_DELETE_LIBRARY -> api.deleteLibrary(op.paperId)
                    OP_RECORD_VIEW -> api.recordInteraction(op.paperId, "view")
                    OP_DISMISS_REC -> {
                        val dto = json.decodeFromString<DismissRecommendationDto>(op.payloadJson)
                        api.dismissRecommendation(
                            paperId = dto.paperId ?: op.paperId,
                            topic = dto.topic,
                            reason = dto.reason
                        )
                    }
                    OP_CREATE_COLLECTION -> {
                        val dto = json.decodeFromString<CreateCollectionDto>(op.payloadJson)
                        api.createCollection(
                            id = dto.id ?: op.paperId,
                            name = dto.name,
                            description = dto.description,
                            colorHex = dto.colorHex
                        )
                    }
                    OP_DELETE_COLLECTION -> api.deleteCollection(op.paperId)
                    OP_ADD_COLLECTION_PAPER -> {
                        val dto = json.decodeFromString<CollectionPaperSyncDto>(op.payloadJson)
                        api.addPaperToCollection(dto.collectionId, dto.paperId)
                    }
                    OP_REMOVE_COLLECTION_PAPER -> {
                        val dto = json.decodeFromString<CollectionPaperSyncDto>(op.payloadJson)
                        api.removePaperFromCollection(dto.collectionId, dto.paperId)
                    }
                    OP_CREATE_NOTE -> {
                        val dto = json.decodeFromString<CreatePaperNoteDto>(op.payloadJson)
                        api.createPaperNote(op.paperId, dto)
                    }
                    OP_DELETE_NOTE -> {
                        val dto = json.decodeFromString<DeleteNoteSyncDto>(op.payloadJson)
                        api.deletePaperNote(dto.paperId, dto.noteId)
                    }
                }
                dao.deletePendingSyncOp(op.id)
            } catch (_: Exception) {
                return Result.retry()
            }
        }

        return Result.success()
    }

    companion object {
        const val UNIQUE_WORK_NAME = "paperpulse_pending_sync"
        const val OP_UPSERT_LIBRARY = "UPSERT_LIBRARY"
        const val OP_DELETE_LIBRARY = "DELETE_LIBRARY"
        const val OP_RECORD_VIEW = "RECORD_VIEW"
        const val OP_DISMISS_REC = "DISMISS_REC"
        const val OP_CREATE_COLLECTION = "CREATE_COLLECTION"
        const val OP_DELETE_COLLECTION = "DELETE_COLLECTION"
        const val OP_ADD_COLLECTION_PAPER = "ADD_COLLECTION_PAPER"
        const val OP_REMOVE_COLLECTION_PAPER = "REMOVE_COLLECTION_PAPER"
        const val OP_CREATE_NOTE = "CREATE_NOTE"
        const val OP_DELETE_NOTE = "DELETE_NOTE"
    }
}
