package com.paperpulse.data.worker

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import com.paperpulse.BuildConfig
import com.paperpulse.data.local.OfflineArticleEntity
import com.paperpulse.data.local.PaperPulseDatabase
import com.paperpulse.data.local.SettingsStore
import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.OfflineState
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

/**
 * Background WorkManager worker that downloads papers for 100% offline reading:
 * - If the paper has a valid PDF: streams it with HTTP Range resume to local storage.
 * - If the paper has NO PDF: fetches the Rust-extracted clean article JSON and saves it in Room.
 * - If extraction fails permanently: persists local metadata + abstract fallback so it is still readable offline.
 */
class OfflinePaperDownloadWorker(
    appContext: Context,
    params: WorkerParameters
) : CoroutineWorker(appContext, params) {

    private val json = Json { ignoreUnknownKeys = true }

    override suspend fun doWork(): Result {
        val paperId = inputData.getString(KEY_PAPER_ID) ?: return Result.failure()
        val db = PaperPulseDatabase.getInstance(applicationContext)
        val dao = db.dao()
        val settingsStore = SettingsStore(applicationContext)
        val api = PaperPulseApi(
            baseUrlProvider = { settingsStore.current().backendBaseUrl },
            devUserIdProvider = {
                if (BuildConfig.DEV_BYPASS_AUTH) settingsStore.current().devUserId else null
            }
        )

        val localPaper = dao.getPaper(paperId)
        dao.updateOfflineStatus(paperId, OfflineState.DOWNLOADING.name, 5, null)

        return try {
            val content = api.resolveContent(paperId)
            if (content.kind == "pdf" && !content.pdfEndpoint.isNullOrBlank()) {
                val offlineDir = File(applicationContext.filesDir, "offline_papers")
                val targetFile = SecurityUtils.safeOfflinePdfFile(offlineDir, paperId)

                api.downloadPdfResumable(
                    pdfEndpoint = content.pdfEndpoint,
                    targetFile = targetFile,
                    onProgress = { pct ->
                        dao.updateOfflineStatus(paperId, OfflineState.DOWNLOADING.name, pct, null)
                    }
                )

                dao.updateOfflineStatus(
                    paperId = paperId,
                    state = OfflineState.READY_PDF.name,
                    progress = 100,
                    localPath = targetFile.absolutePath
                )
                Result.success()
            } else {
                val sections = content.sections.ifEmpty {
                    listOf(
                        ArticleSection(
                            heading = "Resumen guardado offline",
                            body = content.abstractText
                                ?: localPaper?.abstractText
                                ?: "Metadatos guardados sin conexión."
                        )
                    )
                }

                dao.upsertOfflineArticle(
                    OfflineArticleEntity(
                        paperId = paperId,
                        title = content.title ?: localPaper?.title ?: paperId,
                        authorsJson = json.encodeToString(content.authors),
                        abstractText = content.abstractText ?: localPaper?.abstractText,
                        sectionsJson = json.encodeToString(sections),
                        sourceUrl = content.sourceUrl ?: localPaper?.oaUrl ?: localPaper?.landingUrl,
                        isPartialFallback = content.isPartialFallback,
                        extractedAtEpochMs = System.currentTimeMillis()
                    )
                )

                val finalState = if (content.isPartialFallback) {
                    OfflineState.PARTIAL_OFFLINE
                } else {
                    OfflineState.READY_ARTICLE
                }
                dao.updateOfflineStatus(paperId, finalState.name, 100, null)
                Result.success()
            }
        } catch (ex: Exception) {
            if (runAttemptCount < 3) {
                dao.updateOfflineStatus(paperId, OfflineState.QUEUED.name, 0, null)
                Result.retry()
            } else {
                // Guarantee partial offline fallback with cached metadata/abstract on final failure
                if (localPaper != null) {
                    val fallbackSections = listOf(
                        ArticleSection(
                            heading = "Resumen guardado offline",
                            body = localPaper.abstractText
                                ?: "No se pudo descargar el contenido completo. Puedes reintentar cuando haya conexión."
                        )
                    )
                    dao.upsertOfflineArticle(
                        OfflineArticleEntity(
                            paperId = paperId,
                            title = localPaper.title,
                            authorsJson = localPaper.authorsJson,
                            abstractText = localPaper.abstractText,
                            sectionsJson = json.encodeToString(fallbackSections),
                            sourceUrl = localPaper.oaUrl ?: localPaper.landingUrl,
                            isPartialFallback = true,
                            extractedAtEpochMs = System.currentTimeMillis()
                        )
                    )
                    dao.updateOfflineStatus(paperId, OfflineState.PARTIAL_OFFLINE.name, 100, null)
                } else {
                    dao.updateOfflineStatus(paperId, OfflineState.FAILED.name, 0, null)
                }
                Result.failure()
            }
        }
    }

    companion object {
        const val KEY_PAPER_ID = "paper_id"
        fun uniqueWorkName(paperId: String): String = "offline_paper_$paperId"
    }
}
