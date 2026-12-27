package com.paperpulse.domain.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class PaperFormat {
    @SerialName("pdf")
    PDF,

    @SerialName("html")
    HTML
}

@Serializable
enum class ReadingStatus(val apiValue: String) {
    @SerialName("to_read")
    TO_READ("to_read"),

    @SerialName("reading")
    READING("reading"),

    @SerialName("read")
    READ("read");

    companion object {
        fun fromApi(value: String): ReadingStatus =
            entries.firstOrNull { it.apiValue == value } ?: TO_READ
    }
}

enum class OfflineState {
    NONE,
    QUEUED,
    DOWNLOADING,
    READY_PDF,
    READY_ARTICLE,
    PARTIAL_OFFLINE,
    FAILED;

    val isAvailableOffline: Boolean
        get() = this == READY_PDF || this == READY_ARTICLE || this == PARTIAL_OFFLINE
}

enum class ThemePalette(val displayName: String) {
    AMETHYST("Amatista Académico"),
    PLUM("Ciruela Intenso")
}

enum class ThemeMode(val displayName: String) {
    SYSTEM("Sistema"),
    LIGHT("Claro"),
    DARK("Oscuro")
}

data class AppSettings(
    val palette: ThemePalette = ThemePalette.AMETHYST,
    val themeMode: ThemeMode = ThemeMode.DARK,
    val backendBaseUrl: String = "http://10.0.2.2:8080",
    val autoDownloadOnSave: Boolean = true,
    val wifiOnlyDownloads: Boolean = false,
    val autoHideReaderBars: Boolean = true,
    val showPdfPageButtons: Boolean = false,
    val showPageIndicatorOnFlip: Boolean = true,
    val devBypassLogin: Boolean = true,
    val devUserId: String = "dev-local-user"
)

@Serializable
data class Paper(
    val id: String,
    val doi: String? = null,
    val title: String,
    val authors: List<String> = emptyList(),
    val year: Int = 2025,
    val publishedDate: String? = null,
    val topic: String = "General",
    val topics: List<String> = emptyList(),
    val source: String = "OpenAlex",
    val format: PaperFormat = PaperFormat.HTML,
    val citations: Int = 0,
    val abstractText: String? = null,
    val oaUrl: String? = null,
    val pdfUrl: String? = null,
    val landingUrl: String? = null,
    val language: String? = null,
    val fieldTag: String? = null,
    val secondaryFieldTag: String? = null
) {
    val displayFieldTag: String
        get() = fieldTag?.takeIf { it.isNotBlank() } ?: topic.takeIf { it.isNotBlank() && !it.contains('.') } ?: "Interdisciplinario"

    val displaySecondaryFieldTag: String?
        get() = secondaryFieldTag
            ?.trim()
            ?.takeIf { it.isNotEmpty() && !it.equals(displayFieldTag, ignoreCase = true) }

    val isLikelySpanish: Boolean
        get() {
            val lang = language?.trim()?.lowercase()
            if (lang != null) return lang.startsWith("es")
            val sample = "$title ${abstractText.orEmpty()}".lowercase()
            val spanishHints = listOf(" los ", " las ", " una ", " para ", " con ", " del ", " sobre ", " estudio ")
            return spanishHints.count { sample.contains(it) } >= 2
        }
}

data class PaginatedPapers(
    val items: List<Paper>,
    val nextCursor: String? = null,
    val cached: Boolean = false
)

data class LibraryItem(
    val paper: Paper,
    val status: ReadingStatus,
    val progressPct: Int,
    val currentPage: Int?,
    val totalPages: Int?,
    val offlineState: OfflineState,
    val localPdfPath: String?,
    val downloadProgressPct: Int,
    val updatedAtEpochMs: Long
)

data class PaperCollection(
    val id: String,
    val name: String,
    val description: String? = null,
    val colorHex: String? = null,
    val paperIds: Set<String> = emptySet(),
    val updatedAtEpochMs: Long = System.currentTimeMillis()
) {
    val paperCount: Int
        get() = paperIds.size
}

enum class NoteKind(val apiValue: String, val displayName: String) {
    NOTE("note", "Nota"),
    HIGHLIGHT("highlight", "Subrayado"),
    BOOKMARK("bookmark", "Marcador");

    companion object {
        fun fromApi(value: String): NoteKind =
            entries.firstOrNull { it.apiValue.equals(value, ignoreCase = true) } ?: NOTE
    }
}

data class PaperNote(
    val id: String,
    val paperId: String,
    val kind: NoteKind,
    val pageNumber: Int? = null,
    val sectionHeading: String? = null,
    val quoteText: String? = null,
    val body: String? = null,
    val colorHex: String? = null,
    val createdAtEpochMs: Long = System.currentTimeMillis(),
    val updatedAtEpochMs: Long = System.currentTimeMillis()
)

@Serializable
data class TopicAffinity(
    val topic: String,
    val score: Double,
    val percentage: Int
)

@Serializable
data class RecommendationItem(
    val paper: Paper,
    val matchScore: Int,
    val reasonTopic: String,
    val reasonSummary: String? = null
)

@Serializable
data class RecommendationsBundle(
    val topicProfile: List<TopicAffinity> = emptyList(),
    val items: List<RecommendationItem> = emptyList()
)

@Serializable
data class ArticleSection(
    val heading: String,
    val body: String
)

@Serializable
data class PdfPageText(
    val pageNumber: Int,
    val text: String
)

@Serializable
data class PdfOutlineItem(
    val title: String,
    val pageNumber: Int
)

@Serializable
data class PdfPageIndex(
    val paperId: String,
    val totalPages: Int = 0,
    val pages: List<PdfPageText> = emptyList(),
    val outline: List<PdfOutlineItem> = emptyList()
)

@Serializable
data class GlossaryTerm(
    val term: String,
    val definition: String
)

@Serializable
data class PaperSummary(
    val paperId: String,
    val language: String = "es",
    val objective: String,
    val methodology: String,
    val findings: String,
    val limitations: String? = null,
    val glossary: List<GlossaryTerm> = emptyList(),
    val provider: String = "extractive",
    val generatedAt: String? = null
)

sealed class ResolvedPaperContent {
    data class LocalPdf(
        val paper: Paper,
        val filePath: String
    ) : ResolvedPaperContent()

    data class RemotePdf(
        val paper: Paper,
        val pdfEndpoint: String,
        val sourceUrl: String?,
        val supportsRange: Boolean
    ) : ResolvedPaperContent()

    data class OfflineArticle(
        val paper: Paper,
        val displayTitle: String = paper.title,
        val abstractText: String?,
        val sections: List<ArticleSection>,
        val sourceUrl: String?,
        val isPartialFallback: Boolean,
        val fromOfflineCache: Boolean,
        val translatedTo: String? = null
    ) : ResolvedPaperContent()
}
