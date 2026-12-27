package com.paperpulse.ui.screens

import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color as AndroidColor
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroidSize
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Toc
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material.icons.outlined.FormatQuote
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.paperpulse.domain.ReaderSearchEngine
import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.AppSettings
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperNote
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.ResolvedPaperContent
import com.paperpulse.ui.ReaderUiState
import com.paperpulse.ui.theme.PaperPulseTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.math.abs

@Composable
fun ReaderScreen(
    state: ReaderUiState,
    settings: AppSettings,
    libraryMap: Map<String, LibraryItem>,
    notes: List<PaperNote> = emptyList(),
    onBack: () -> Unit,
    onOpenSettings: () -> Unit,
    onMarkRead: (Paper) -> Unit,
    onUpdatePageProgress: (Paper, Int, Int) -> Unit,
    onAdjustFont: (Int) -> Unit,
    onToggleWebView: () -> Unit,
    onToggleTranslate: (String) -> Unit,
    onRetryExtract: (String) -> Unit,
    onGenerateSummary: (String) -> Unit = {},
    onCreateNote: (NoteKind, Int?, String?, String?, String?, String?) -> Unit = { _, _, _, _, _, _ -> },
    onDeleteNote: (String) -> Unit = {}
) {
    val ext = PaperPulseTheme.extended
    val displayed = state.activeContent
    val currentPaper = when (displayed) {
        is ResolvedPaperContent.LocalPdf -> displayed.paper
        is ResolvedPaperContent.RemotePdf -> displayed.paper
        is ResolvedPaperContent.OfflineArticle -> displayed.paper
        null -> null
    }
    val hasOriginalPdf = state.content is ResolvedPaperContent.LocalPdf
    val libItem = currentPaper?.let { libraryMap[it.id] }
    val isRead = libItem?.status == ReadingStatus.READ
    val canOfferTranslation = currentPaper != null && !currentPaper.isLikelySpanish
    var showCitationSheet by remember { mutableStateOf(false) }
    var showNotesSheet by remember { mutableStateOf(false) }
    var showSummarySheet by remember { mutableStateOf(false) }

    // Full-screen immersive PDF mode with auto-hiding overlay controls
    if (!state.isLoading && state.error == null && displayed is ResolvedPaperContent.LocalPdf) {
        ImmersiveTouchPdfReader(
            paper = displayed.paper,
            filePath = displayed.filePath,
            initialPage = (libItem?.currentPage ?: 1) - 1,
            isRead = isRead,
            canTranslate = canOfferTranslation,
            isTranslating = state.isTranslating,
            translationError = state.translationError,
            autoHideBars = settings.autoHideReaderBars,
            showPageButtons = settings.showPdfPageButtons,
            showPageIndicatorOnFlip = settings.showPageIndicatorOnFlip,
            pdfPageIndex = state.pdfPageIndex,
            isIndexingPdf = state.isIndexingPdf,
            isExternalSheetOpen = showCitationSheet || showSummarySheet,
            notes = notes,
            onBack = onBack,
            onOpenSettings = onOpenSettings,
            onOpenCitations = { showCitationSheet = true },
            onOpenSummary = {
                showSummarySheet = true
                if (state.summary == null && !state.isSummarizing) {
                    onGenerateSummary(displayed.paper.id)
                }
            },
            onMarkRead = { onMarkRead(displayed.paper) },
            onPageChanged = { pageOneBased, total ->
                onUpdatePageProgress(displayed.paper, pageOneBased, total)
            },
            onTranslateClick = { onToggleTranslate(displayed.paper.id) },
            onRetryLoad = { onRetryExtract(displayed.paper.id) },
            onCreateNote = onCreateNote,
            onDeleteNote = onDeleteNote
        )
        if (showCitationSheet) {
            CitationSheet(
                papers = listOf(displayed.paper),
                headerTitle = displayed.paper.title,
                onDismiss = { showCitationSheet = false }
            )
        }
        if (showSummarySheet) {
            SummaryModalSheet(
                paperTitle = displayed.paper.title,
                summary = state.summary,
                isLoading = state.isSummarizing,
                error = state.summaryError,
                onGenerate = { onGenerateSummary(displayed.paper.id) },
                onDismiss = { showSummarySheet = false }
            )
        }
        return
    }

    // Standard chrome for loading, errors, Spanish translation view, HTML Reader Mode, and Web page view
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surface,
            tonalElevation = 2.dp,
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedButton(
                    onClick = onBack,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Text("← Volver", fontSize = 12.sp)
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    if (canOfferTranslation && currentPaper != null) {
                        OutlinedButton(
                            onClick = { onToggleTranslate(currentPaper.id) },
                            enabled = !state.isTranslating,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                        ) {
                            if (state.isTranslating) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(14.dp),
                                    strokeWidth = 2.dp
                                )
                            } else {
                                Text(
                                    text = when {
                                        state.showingTranslation && hasOriginalPdf -> "Volver al PDF"
                                        state.showingTranslation -> "Ver en inglés"
                                        else -> "Traducir ES"
                                    },
                                    fontSize = 12.sp
                                )
                            }
                        }
                    }

                    if (currentPaper != null) {
                        Button(
                            onClick = { onMarkRead(currentPaper) },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                        ) {
                            Text(if (isRead) "Leído ✓" else "Leído", fontSize = 12.sp)
                        }
                        IconButton(
                            onClick = { showNotesSheet = true },
                            modifier = Modifier.size(34.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.EditNote,
                                contentDescription = "Notas y marcadores",
                                tint = MaterialTheme.colorScheme.primary
                            )
                        }
                        IconButton(
                            onClick = { showCitationSheet = true },
                            modifier = Modifier.size(34.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.FormatQuote,
                                contentDescription = "Citar paper",
                                tint = MaterialTheme.colorScheme.primary
                            )
                        }
                    }

                    IconButton(
                        onClick = onOpenSettings,
                        modifier = Modifier.size(34.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Tune,
                            contentDescription = "Ajustes y Temas",
                            tint = MaterialTheme.colorScheme.primary
                        )
                    }
                }
            }
        }
        HorizontalDivider(color = ext.border)

        if (state.isTranslating) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                color = MaterialTheme.colorScheme.primary
            )
        }

        if (state.translationError != null) {
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    text = state.translationError,
                    color = MaterialTheme.colorScheme.onErrorContainer,
                    fontSize = 12.sp,
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp)
                )
            }
        }

        when {
            state.isLoading -> {
                Box(
                    modifier = Modifier.fillMaxSize(),
                    contentAlignment = Alignment.Center
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        CircularProgressIndicator()
                        Text(
                            text = "Cargando paper (PDF o Modo Lectura Rust)...",
                            color = ext.textMuted,
                            fontSize = 13.sp
                        )
                    }
                }
            }

            state.error != null -> {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(20.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(text = state.error, color = MaterialTheme.colorScheme.error)
                }
            }

            displayed is ResolvedPaperContent.OfflineArticle -> {
                val safeWebUrl = resolveWebPageUrl(displayed.paper, displayed.sourceUrl)
                if (state.showWebView && safeWebUrl != null) {
                    SafeOriginalWebView(
                        url = safeWebUrl,
                        hasOriginalPdf = hasOriginalPdf,
                        onBackToReader = onToggleWebView,
                        onBackToPdf = {
                            onToggleWebView()
                            if (state.showingTranslation) {
                                onToggleTranslate(displayed.paper.id)
                            }
                        }
                    )
                } else {
                    ExtractedArticleReaderBody(
                        article = displayed,
                        hasOriginalPdf = hasOriginalPdf,
                        webPageUrl = safeWebUrl,
                        fontSizeSp = state.fontSizeSp,
                        canTranslate = canOfferTranslation,
                        showingTranslation = state.showingTranslation,
                        isTranslating = state.isTranslating,
                        summary = state.summary,
                        isSummarizing = state.isSummarizing,
                        summaryError = state.summaryError,
                        onAdjustFont = onAdjustFont,
                        onOpenWebPage = onToggleWebView,
                        onToggleTranslate = { onToggleTranslate(displayed.paper.id) },
                        onRetryExtract = { onRetryExtract(displayed.paper.id) },
                        onGenerateSummary = { onGenerateSummary(displayed.paper.id) }
                    )
                }
            }

            else -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("Selecciona un paper para leer", color = ext.textMuted)
                }
            }
        }
    }

    if (showCitationSheet && currentPaper != null) {
        CitationSheet(
            papers = listOf(currentPaper),
            headerTitle = currentPaper.title,
            onDismiss = { showCitationSheet = false }
        )
    }

    if (showNotesSheet && currentPaper != null) {
        val sectionHeadings = (displayed as? ResolvedPaperContent.OfflineArticle)
            ?.sections
            ?.map { it.heading }
            .orEmpty()
        NotesSheet(
            paperTitle = currentPaper.title,
            currentPage = null,
            sectionHeadings = sectionHeadings,
            notes = notes,
            onCreateNote = onCreateNote,
            onDeleteNote = onDeleteNote,
            onDismiss = { showNotesSheet = false }
        )
    }
}

/**
 * Returns an HTML web page URL suitable for WebView (never a raw .pdf file URL,
 * since Android WebView cannot render raw PDFs and displays a blank white screen).
 */
private fun resolveWebPageUrl(paper: Paper, candidateUrl: String?): String? {
    val candidates = listOfNotNull(paper.landingUrl, candidateUrl, paper.doi)
    return candidates
        .map { it.trim() }
        .firstOrNull { url ->
            (url.startsWith("https://") || url.startsWith("http://")) &&
                !url.lowercase().substringBefore('?').endsWith(".pdf")
        }
}

@Composable
private fun ImmersiveTouchPdfReader(
    paper: Paper,
    filePath: String,
    initialPage: Int,
    isRead: Boolean,
    canTranslate: Boolean,
    isTranslating: Boolean,
    translationError: String?,
    autoHideBars: Boolean,
    showPageButtons: Boolean,
    showPageIndicatorOnFlip: Boolean,
    pdfPageIndex: PdfPageIndex?,
    isIndexingPdf: Boolean,
    isExternalSheetOpen: Boolean,
    notes: List<PaperNote>,
    onBack: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenCitations: () -> Unit,
    onOpenSummary: () -> Unit,
    onMarkRead: () -> Unit,
    onPageChanged: (Int, Int) -> Unit,
    onTranslateClick: () -> Unit,
    onRetryLoad: () -> Unit,
    onCreateNote: (NoteKind, Int?, String?, String?, String?, String?) -> Unit,
    onDeleteNote: (String) -> Unit
) {
    val ext = PaperPulseTheme.extended
    val scope = rememberCoroutineScope()
    val renderMutex = remember(filePath) { Mutex() }

    var renderError by remember(filePath) { mutableStateOf<String?>(null) }
    val rendererHolder = remember(filePath) {
        runCatching {
            val file = File(filePath)
            if (!file.exists() || file.length() < 64L) {
                error("El archivo PDF local está incompleto o no existe")
            }
            val pfd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
            val renderer = PdfRenderer(pfd)
            pfd to renderer
        }.onFailure { err ->
            renderError = err.message ?: "No se pudo abrir el PDF localmente"
        }.getOrNull()
    }

    DisposableEffect(rendererHolder) {
        onDispose {
            rendererHolder?.second?.close()
            rendererHolder?.first?.close()
        }
    }

    val totalPages = (rendererHolder?.second?.pageCount ?: 1).coerceAtLeast(1)
    val safeInitialPage = initialPage.coerceIn(0, totalPages - 1)
    val pagerState = rememberPagerState(initialPage = safeInitialPage, pageCount = { totalPages })

    var showOverlay by remember { mutableStateOf(true) }
    var showNotesSheet by remember { mutableStateOf(false) }
    var showOutlineSheet by remember { mutableStateOf(false) }
    var showSearchBar by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var activeMatchIdx by remember { mutableIntStateOf(0) }
    var interactionTick by remember { mutableIntStateOf(0) }

    val pdfMatches = remember(pdfPageIndex, searchQuery) {
        ReaderSearchEngine.searchPdfPages(pdfPageIndex?.pages.orEmpty(), searchQuery)
    }
    LaunchedEffect(pdfMatches.size, searchQuery) {
        activeMatchIdx = 0
        if (pdfMatches.isNotEmpty()) {
            val target = (pdfMatches.first().pageNumber - 1).coerceIn(0, totalPages - 1)
            pagerState.animateScrollToPage(target)
        }
    }
    var showPageBadge by remember { mutableStateOf(showPageIndicatorOnFlip) }
    var pageBadgeTick by remember { mutableIntStateOf(0) }

    var zoomScale by remember { mutableFloatStateOf(1f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }
    var viewportSize by remember { mutableStateOf(IntSize.Zero) }

    val pageBitmaps = remember(filePath) { mutableStateMapOf<Int, Bitmap>() }

    // Comfortable auto-hide (5s) for top/bottom banner; pauses while searching or viewing any sheet
    val holdOverlayOpen = isTranslating ||
        renderError != null ||
        showSearchBar ||
        showNotesSheet ||
        showOutlineSheet ||
        isExternalSheetOpen

    LaunchedEffect(showOverlay, interactionTick, holdOverlayOpen, autoHideBars) {
        if (!autoHideBars) {
            showOverlay = true
        } else if (showOverlay && !holdOverlayOpen) {
            delay(5000)
            showOverlay = false
        }
    }

    // Hide overlay when the user swipes pages (unless search bar or a modal sheet is open)
    LaunchedEffect(pagerState.isScrollInProgress, autoHideBars, holdOverlayOpen) {
        if (autoHideBars && pagerState.isScrollInProgress && showOverlay && !holdOverlayOpen) {
            showOverlay = false
        }
    }

    // Standalone page badge: appears on first entry and on every page change, then fades out cleanly
    LaunchedEffect(pagerState.currentPage, showPageIndicatorOnFlip) {
        zoomScale = 1f
        panOffset = Offset.Zero
        if (rendererHolder != null) {
            onPageChanged(pagerState.currentPage + 1, totalPages)
        }
        val current = pagerState.currentPage
        val toRemove = pageBitmaps.keys.filter { abs(it - current) > 2 }
        toRemove.forEach { pageBitmaps.remove(it) }

        if (showPageIndicatorOnFlip && rendererHolder != null) {
            showPageBadge = true
            pageBadgeTick++
        } else {
            showPageBadge = false
        }
    }

    LaunchedEffect(showPageBadge, pageBadgeTick, showPageIndicatorOnFlip) {
        if (showPageBadge && showPageIndicatorOnFlip) {
            delay(1600)
            showPageBadge = false
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .onSizeChanged { viewportSize = it }
    ) {
        val err = renderError
        if (err != null || rendererHolder == null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(20.dp),
                contentAlignment = Alignment.Center
            ) {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Text("No se pudo abrir el PDF", fontWeight = FontWeight.Bold)
                        Text(err ?: "Archivo no disponible", color = ext.textMuted, fontSize = 12.sp)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(onClick = onRetryLoad) {
                                Text("Reintentar PDF", fontSize = 12.sp)
                            }
                            OutlinedButton(onClick = onTranslateClick) {
                                Text("Traducir / Modo Lectura", fontSize = 12.sp)
                            }
                        }
                    }
                }
            }
        } else {
            val renderer = rendererHolder.second

            HorizontalPager(
                state = pagerState,
                userScrollEnabled = zoomScale <= 1.05f,
                beyondViewportPageCount = 1,
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(autoHideBars) {
                        detectTapGestures(
                            onTap = {
                                if (autoHideBars) {
                                    showOverlay = !showOverlay
                                    interactionTick++
                                }
                            },
                            onDoubleTap = {
                                if (zoomScale > 1.2f) {
                                    zoomScale = 1f
                                    panOffset = Offset.Zero
                                } else {
                                    zoomScale = 2.2f
                                    panOffset = Offset.Zero
                                    if (autoHideBars) showOverlay = false
                                }
                            }
                        )
                    }
                    .pointerInput(viewportSize, autoHideBars) {
                        awaitEachGesture {
                            awaitFirstDown(requireUnconsumed = false)
                            do {
                                val event = awaitPointerEvent()
                                val pointerCount = event.changes.count { it.pressed }
                                if (pointerCount >= 2) {
                                    val zoomChange = event.calculateZoom()
                                    val panChange = event.calculatePan()
                                    val centroidSize = event.calculateCentroidSize(useCurrent = false)
                                    if (centroidSize > 0f && (zoomChange != 1f || panChange != Offset.Zero)) {
                                        val newZoom = (zoomScale * zoomChange).coerceIn(1f, 4f)
                                        val maxX = ((viewportSize.width * (newZoom - 1f)) / 2f).coerceAtLeast(0f)
                                        val maxY = ((viewportSize.height * (newZoom - 1f)) / 2f).coerceAtLeast(0f)
                                        zoomScale = newZoom
                                        panOffset = if (newZoom <= 1.02f) {
                                            Offset.Zero
                                        } else {
                                            Offset(
                                                x = (panOffset.x + panChange.x).coerceIn(-maxX, maxX),
                                                y = (panOffset.y + panChange.y).coerceIn(-maxY, maxY)
                                            )
                                        }
                                        if (autoHideBars && showOverlay) showOverlay = false
                                        event.changes.forEach { change ->
                                            if (change.positionChanged()) change.consume()
                                        }
                                    }
                                } else if (pointerCount == 1 && zoomScale > 1.05f) {
                                    val panChange = event.calculatePan()
                                    if (panChange != Offset.Zero) {
                                        val maxX = ((viewportSize.width * (zoomScale - 1f)) / 2f).coerceAtLeast(0f)
                                        val maxY = ((viewportSize.height * (zoomScale - 1f)) / 2f).coerceAtLeast(0f)
                                        panOffset = Offset(
                                            x = (panOffset.x + panChange.x).coerceIn(-maxX, maxX),
                                            y = (panOffset.y + panChange.y).coerceIn(-maxY, maxY)
                                        )
                                        event.changes.forEach { change ->
                                            if (change.positionChanged()) change.consume()
                                        }
                                    }
                                }
                            } while (event.changes.any { it.pressed })
                        }
                    }
            ) { pageIndex ->
                val bmp = pageBitmaps[pageIndex]
                LaunchedEffect(renderer, pageIndex) {
                    if (pageBitmaps[pageIndex] == null) {
                        val rendered = withContext(Dispatchers.IO) {
                            renderMutex.withLock {
                                runCatching {
                                    renderer.openPage(pageIndex).use { page ->
                                        val targetW = (page.width * 2.5f).toInt().coerceIn(800, 2200)
                                        val ratio = targetW.toFloat() / page.width.coerceAtLeast(1)
                                        val targetH = (page.height * ratio).toInt().coerceIn(900, 3200)
                                        val bitmap = Bitmap.createBitmap(targetW, targetH, Bitmap.Config.ARGB_8888)
                                        bitmap.eraseColor(AndroidColor.WHITE)
                                        page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                                        bitmap
                                    }
                                }.getOrNull()
                            }
                        }
                        if (rendered != null) {
                            pageBitmaps[pageIndex] = rendered
                        }
                    }
                }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 6.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center
                ) {
                    if (bmp != null) {
                        val isCurrent = pageIndex == pagerState.currentPage
                        Image(
                            bitmap = bmp.asImageBitmap(),
                            contentDescription = "Página PDF ${pageIndex + 1}",
                            contentScale = ContentScale.Fit,
                            modifier = Modifier
                                .fillMaxSize()
                                .graphicsLayer {
                                    if (isCurrent) {
                                        scaleX = zoomScale
                                        scaleY = zoomScale
                                        translationX = panOffset.x
                                        translationY = panOffset.y
                                    }
                                }
                        )
                    } else {
                        CircularProgressIndicator()
                    }
                }
            }

            // Standalone page indicator badge (outside the banner): shown on entry and on every page change
            val bottomBarVisible = showOverlay && (showPageButtons || zoomScale > 1.05f)
            AnimatedVisibility(
                visible = showPageIndicatorOnFlip && showPageBadge,
                enter = fadeIn(animationSpec = tween(140)),
                exit = fadeOut(animationSpec = tween(180)),
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = if (bottomBarVisible) 72.dp else 18.dp)
            ) {
                Surface(
                    shape = RoundedCornerShape(999.dp),
                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.88f),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.55f)),
                    shadowElevation = 4.dp
                ) {
                    Text(
                        text = "Pág. ${pagerState.currentPage + 1} / $totalPages" +
                            if (zoomScale > 1.05f) " · ${(zoomScale * 100).toInt()}%" else "",
                        color = MaterialTheme.colorScheme.onSurface,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp)
                    )
                }
            }
        }

        // AUTO-HIDING TOP OVERLAY BANNER (clean 2-row layout so no buttons ever clip on phones)
        AnimatedVisibility(
            visible = showOverlay || isTranslating || showSearchBar,
            enter = fadeIn(animationSpec = tween(140)) + slideInVertically(animationSpec = tween(160)) { -it },
            exit = fadeOut(animationSpec = tween(160)) + slideOutVertically(animationSpec = tween(160)) { -it },
            modifier = Modifier.align(Alignment.TopCenter)
        ) {
            Surface(
                color = MaterialTheme.colorScheme.surface.copy(alpha = 0.96f),
                shadowElevation = 6.dp,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column {
                    // Row 1: Back + Translate + Read + Settings
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedButton(
                            onClick = onBack,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            Text("← Volver", fontSize = 12.sp)
                        }

                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            if (canTranslate) {
                                OutlinedButton(
                                    onClick = {
                                        interactionTick++
                                        onTranslateClick()
                                    },
                                    enabled = !isTranslating,
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                ) {
                                    if (isTranslating) {
                                        CircularProgressIndicator(
                                            modifier = Modifier.size(14.dp),
                                            strokeWidth = 2.dp
                                        )
                                    } else {
                                        Text("Traducir ES", fontSize = 12.sp)
                                    }
                                }
                            }

                            Button(
                                onClick = {
                                    interactionTick++
                                    onMarkRead()
                                },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Text(if (isRead) "Leído ✓" else "Leído", fontSize = 12.sp)
                            }

                            IconButton(
                                onClick = {
                                    interactionTick++
                                    onOpenSettings()
                                },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Tune,
                                    contentDescription = "Ajustes y Temas",
                                    tint = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                    }

                    // Row 2: Research tools bar (horizontally scrollable, labeled & easy to tap)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(ext.surfaceSoft.copy(alpha = 0.96f))
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        PdfToolChip(
                            label = "Buscar",
                            icon = Icons.Outlined.Search,
                            active = showSearchBar,
                            onClick = {
                                interactionTick++
                                showSearchBar = !showSearchBar
                            }
                        )
                        PdfToolChip(
                            label = "Índice",
                            icon = Icons.AutoMirrored.Outlined.Toc,
                            active = showOutlineSheet,
                            onClick = {
                                interactionTick++
                                showOutlineSheet = true
                            }
                        )
                        PdfToolChip(
                            label = "Resumen",
                            icon = Icons.Outlined.AutoAwesome,
                            active = false,
                            onClick = {
                                interactionTick++
                                onOpenSummary()
                            }
                        )
                        PdfToolChip(
                            label = if (notes.isNotEmpty()) "Notas (${notes.size})" else "Notas",
                            icon = Icons.Outlined.EditNote,
                            active = showNotesSheet,
                            onClick = {
                                interactionTick++
                                showNotesSheet = true
                            }
                        )
                        PdfToolChip(
                            label = "Citar",
                            icon = Icons.Outlined.FormatQuote,
                            active = false,
                            onClick = {
                                interactionTick++
                                onOpenCitations()
                            }
                        )
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(ext.surfaceSoft.copy(alpha = 0.95f))
                            .padding(horizontal = 14.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = paper.title,
                            color = ext.textMuted,
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 8.dp)
                        )
                        Text(
                            text = when {
                                isTranslating -> "Traduciendo..."
                                canTranslate -> "EN → ES"
                                else -> "PDF"
                            },
                            color = MaterialTheme.colorScheme.primary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                    }

                    if (isTranslating) {
                        LinearProgressIndicator(
                            modifier = Modifier.fillMaxWidth(),
                            color = MaterialTheme.colorScheme.primary
                        )
                    }

                    if (translationError != null) {
                        Text(
                            text = translationError,
                            color = MaterialTheme.colorScheme.error,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp)
                        )
                    }

                    if (showSearchBar) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(MaterialTheme.colorScheme.surface)
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                OutlinedTextField(
                                    value = searchQuery,
                                    onValueChange = { searchQuery = it.take(80) },
                                    placeholder = { Text("Buscar texto en el PDF...", fontSize = 12.sp) },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f)
                                )
                                IconButton(
                                    enabled = pdfMatches.size > 1,
                                    onClick = {
                                        val next = if (activeMatchIdx <= 0) pdfMatches.lastIndex else activeMatchIdx - 1
                                        activeMatchIdx = next
                                        val target = (pdfMatches[next].pageNumber - 1).coerceIn(0, totalPages - 1)
                                        scope.launch { pagerState.animateScrollToPage(target) }
                                    },
                                    modifier = Modifier.size(34.dp)
                                ) {
                                    Icon(Icons.Outlined.KeyboardArrowUp, contentDescription = "Coincidencia anterior")
                                }
                                IconButton(
                                    enabled = pdfMatches.size > 1,
                                    onClick = {
                                        val next = (activeMatchIdx + 1) % pdfMatches.size
                                        activeMatchIdx = next
                                        val target = (pdfMatches[next].pageNumber - 1).coerceIn(0, totalPages - 1)
                                        scope.launch { pagerState.animateScrollToPage(target) }
                                    },
                                    modifier = Modifier.size(34.dp)
                                ) {
                                    Icon(Icons.Outlined.KeyboardArrowDown, contentDescription = "Siguiente coincidencia")
                                }
                                IconButton(
                                    onClick = {
                                        showSearchBar = false
                                        searchQuery = ""
                                    },
                                    modifier = Modifier.size(34.dp)
                                ) {
                                    Icon(Icons.Outlined.Close, contentDescription = "Cerrar búsqueda")
                                }
                            }
                            if (searchQuery.trim().length >= 2) {
                                val currentMatch = pdfMatches.getOrNull(activeMatchIdx)
                                Text(
                                    text = when {
                                        isIndexingPdf && pdfPageIndex == null -> "Indexando texto del PDF..."
                                        pdfPageIndex == null -> "Índice de texto no disponible sin conexión aún."
                                        currentMatch == null -> "Sin coincidencias para \"$searchQuery\"."
                                        else -> "Pág. ${currentMatch.pageNumber} (${activeMatchIdx + 1}/${pdfMatches.size}) · ${currentMatch.snippet}"
                                    },
                                    color = ext.textMuted,
                                    fontSize = 11.sp,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }

                    HorizontalDivider(color = ext.border)
                }
            }
        }

        // OPTIONAL BOTTOM CONTROLS (only shown if user enables ◀ ▶ page buttons in Settings or needs Zoom Reset)
        AnimatedVisibility(
            visible = showOverlay && rendererHolder != null && (showPageButtons || zoomScale > 1.05f),
            enter = fadeIn(animationSpec = tween(140)) + slideInVertically(animationSpec = tween(160)) { it },
            exit = fadeOut(animationSpec = tween(160)) + slideOutVertically(animationSpec = tween(160)) { it },
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(horizontal = 16.dp, vertical = 14.dp)
        ) {
            Surface(
                shape = RoundedCornerShape(999.dp),
                color = MaterialTheme.colorScheme.surface.copy(alpha = 0.94f),
                border = BorderStroke(1.dp, ext.border),
                shadowElevation = 6.dp
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    if (showPageButtons) {
                        OutlinedButton(
                            onClick = {
                                interactionTick++
                                if (pagerState.currentPage > 0) {
                                    scope.launch { pagerState.animateScrollToPage(pagerState.currentPage - 1) }
                                }
                            },
                            enabled = pagerState.currentPage > 0,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp)
                        ) { Text("◀", fontSize = 12.sp) }

                        Text(
                            text = "Pág. ${pagerState.currentPage + 1} / $totalPages",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold
                        )

                        OutlinedButton(
                            onClick = {
                                interactionTick++
                                if (pagerState.currentPage < totalPages - 1) {
                                    scope.launch { pagerState.animateScrollToPage(pagerState.currentPage + 1) }
                                }
                            },
                            enabled = pagerState.currentPage < totalPages - 1,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp)
                        ) { Text("▶", fontSize = 12.sp) }
                    }

                    if (zoomScale > 1.05f) {
                        OutlinedButton(
                            onClick = {
                                interactionTick++
                                zoomScale = 1f
                                panOffset = Offset.Zero
                            },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp)
                        ) {
                            Text("${(zoomScale * 100).toInt()}% · Reset", fontSize = 12.sp)
                        }
                    }
                }
            }
        }
    }

    if (showNotesSheet) {
        NotesSheet(
            paperTitle = paper.title,
            currentPage = pagerState.currentPage + 1,
            notes = notes,
            onCreateNote = onCreateNote,
            onDeleteNote = onDeleteNote,
            onJumpToPage = { targetPage ->
                val idx = (targetPage - 1).coerceIn(0, totalPages - 1)
                scope.launch { pagerState.animateScrollToPage(idx) }
            },
            onDismiss = { showNotesSheet = false }
        )
    }

    if (showOutlineSheet) {
        PdfOutlineSheet(
            paperTitle = paper.title,
            totalPages = totalPages,
            currentPage = pagerState.currentPage + 1,
            outline = pdfPageIndex?.outline.orEmpty(),
            bookmarks = notes.filter { it.kind == NoteKind.BOOKMARK && it.pageNumber != null },
            isIndexing = isIndexingPdf,
            onJumpToPage = { targetPage ->
                val idx = (targetPage - 1).coerceIn(0, totalPages - 1)
                scope.launch { pagerState.animateScrollToPage(idx) }
            },
            onDismiss = { showOutlineSheet = false }
        )
    }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun SafeOriginalWebView(
    url: String,
    hasOriginalPdf: Boolean,
    onBackToReader: () -> Unit,
    onBackToPdf: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    val context = LocalContext.current
    var pageProgress by remember { mutableIntStateOf(10) }
    var redirectedToPdfDownload by remember { mutableStateOf(false) }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(ext.surfaceSoft)
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            OutlinedButton(
                onClick = onBackToReader,
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Text("← Volver al texto", fontSize = 12.sp)
            }
            OutlinedButton(
                onClick = {
                    if (url.startsWith("https://") || url.startsWith("http://")) {
                        runCatching {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                        }
                    }
                },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Text("Abrir en navegador", fontSize = 12.sp)
            }
        }

        if (pageProgress in 1..99 && !redirectedToPdfDownload) {
            LinearProgressIndicator(
                progress = { pageProgress / 100f },
                modifier = Modifier.fillMaxWidth()
            )
        }

        if (redirectedToPdfDownload) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(20.dp),
                contentAlignment = Alignment.Center
            ) {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Text("Este enlace apunta directamente a un PDF", fontWeight = FontWeight.Bold)
                        Text(
                            "El visor web integrado no renderiza archivos PDF directos. Puedes verlo en el visor PDF nativo de la app o abrirlo en tu navegador.",
                            color = ext.textMuted,
                            fontSize = 12.sp
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (hasOriginalPdf) {
                                Button(onClick = onBackToPdf) {
                                    Text("Abrir visor PDF", fontSize = 12.sp)
                                }
                            }
                            OutlinedButton(onClick = {
                                runCatching {
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                                }
                            }) {
                                Text("Abrir en navegador", fontSize = 12.sp)
                            }
                        }
                    }
                }
            }
        } else {
            AndroidView(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.White),
                factory = { ctx ->
                    WebView(ctx).apply {
                        setBackgroundColor(AndroidColor.WHITE)
                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(
                                view: WebView?,
                                request: WebResourceRequest?
                            ): Boolean {
                                val nextUrl = request?.url?.toString()
                                return !SecurityUtils.isSafeWebUrl(nextUrl)
                            }
                        }
                        webChromeClient = object : WebChromeClient() {
                            override fun onProgressChanged(view: WebView?, newProgress: Int) {
                                pageProgress = newProgress
                            }
                        }
                        setDownloadListener { downloadUrl, _, _, mimeType, _ ->
                            if (mimeType.contains("pdf", ignoreCase = true) ||
                                downloadUrl.lowercase().contains(".pdf")
                            ) {
                                redirectedToPdfDownload = true
                            }
                        }
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        settings.loadWithOverviewMode = true
                        settings.useWideViewPort = true
                        settings.builtInZoomControls = true
                        settings.displayZoomControls = false
                        settings.allowFileAccess = false
                        settings.allowContentAccess = false
                        settings.setGeolocationEnabled(false)
                        settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                        if (SecurityUtils.isSafeWebUrl(url)) {
                            loadUrl(url)
                        }
                    }
                }
            )
        }
    }
}

@Composable
private fun ExtractedArticleReaderBody(
    article: ResolvedPaperContent.OfflineArticle,
    hasOriginalPdf: Boolean,
    webPageUrl: String?,
    fontSizeSp: Int,
    canTranslate: Boolean,
    showingTranslation: Boolean,
    isTranslating: Boolean,
    summary: PaperSummary?,
    isSummarizing: Boolean,
    summaryError: String?,
    onAdjustFont: (Int) -> Unit,
    onOpenWebPage: () -> Unit,
    onToggleTranslate: () -> Unit,
    onRetryExtract: () -> Unit,
    onGenerateSummary: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    var showOutline by remember { mutableStateOf(false) }
    var showArticleSearch by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var activeMatchIdx by remember { mutableIntStateOf(0) }

    val articleMatches = remember(article.sections, searchQuery) {
        ReaderSearchEngine.searchArticleSections(article.sections, searchQuery)
    }
    LaunchedEffect(articleMatches.size, searchQuery) {
        activeMatchIdx = 0
        if (articleMatches.isNotEmpty()) {
            listState.animateScrollToItem(articleMatches.first().sectionIndex + 3)
        }
    }

    val highlightBg = MaterialTheme.colorScheme.primary.copy(alpha = 0.28f)
    val highlightFg = MaterialTheme.colorScheme.onSurface

    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Card(
                shape = RoundedCornerShape(14.dp),
                colors = CardDefaults.cardColors(containerColor = ext.surfaceSoft),
                border = BorderStroke(
                    1.dp,
                    if (article.isPartialFallback && article.translatedTo == null) ext.warning else MaterialTheme.colorScheme.primary
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = when {
                                article.translatedTo == "es" -> "✓ Traducido al Español (guardado offline)"
                                article.isPartialFallback -> "Sin PDF · Resumen guardado offline"
                                article.fromOfflineCache -> "✓ Modo Lectura Offline (guardado)"
                                else -> "✓ Modo Lectura extraído por Rust"
                            },
                            color = if (article.isPartialFallback && article.translatedTo == null) ext.warning else MaterialTheme.colorScheme.primary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.weight(1f)
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            OutlinedButton(
                                onClick = { onAdjustFont(-1) },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                            ) { Text("A−", fontSize = 12.sp) }
                            OutlinedButton(
                                onClick = { onAdjustFont(1) },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                            ) { Text("A+", fontSize = 12.sp) }
                        }
                    }

                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (canTranslate) {
                            Button(
                                onClick = onToggleTranslate,
                                enabled = !isTranslating,
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Text(
                                    text = when {
                                        isTranslating -> "Traduciendo..."
                                        showingTranslation && hasOriginalPdf -> "Volver al PDF"
                                        showingTranslation -> "Ver en inglés"
                                        else -> "Traducir al español"
                                    },
                                    fontSize = 12.sp
                                )
                            }
                        }
                        if (article.sections.size > 1) {
                            OutlinedButton(
                                onClick = { showOutline = true },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Icon(Icons.AutoMirrored.Outlined.Toc, contentDescription = null, modifier = Modifier.size(14.dp))
                                Text(" Índice", fontSize = 12.sp)
                            }
                        }
                        OutlinedButton(
                            onClick = {
                                showArticleSearch = !showArticleSearch
                                if (!showArticleSearch) searchQuery = ""
                            },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            Icon(Icons.Outlined.Search, contentDescription = null, modifier = Modifier.size(14.dp))
                            Text(" Buscar", fontSize = 12.sp)
                        }
                        if (webPageUrl != null) {
                            OutlinedButton(
                                onClick = onOpenWebPage,
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Text("Web", fontSize = 12.sp)
                            }
                        }
                        if (article.isPartialFallback && !showingTranslation) {
                            OutlinedButton(
                                onClick = onRetryExtract,
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Text("Reintentar", fontSize = 12.sp)
                            }
                        }
                    }

                    if (showArticleSearch) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            OutlinedTextField(
                                value = searchQuery,
                                onValueChange = { searchQuery = it.take(80) },
                                placeholder = { Text("Buscar en el artículo...", fontSize = 12.sp) },
                                singleLine = true,
                                modifier = Modifier.weight(1f)
                            )
                            IconButton(
                                enabled = articleMatches.size > 1,
                                onClick = {
                                    val next = if (activeMatchIdx <= 0) articleMatches.lastIndex else activeMatchIdx - 1
                                    activeMatchIdx = next
                                    scope.launch {
                                        listState.animateScrollToItem(articleMatches[next].sectionIndex + 3)
                                    }
                                },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(Icons.Outlined.KeyboardArrowUp, contentDescription = "Anterior")
                            }
                            IconButton(
                                enabled = articleMatches.size > 1,
                                onClick = {
                                    val next = (activeMatchIdx + 1) % articleMatches.size
                                    activeMatchIdx = next
                                    scope.launch {
                                        listState.animateScrollToItem(articleMatches[next].sectionIndex + 3)
                                    }
                                },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(Icons.Outlined.KeyboardArrowDown, contentDescription = "Siguiente")
                            }
                        }
                        if (searchQuery.trim().length >= 2) {
                            val totalHits = articleMatches.sumOf { it.matchCount }
                            Text(
                                text = if (articleMatches.isEmpty()) {
                                    "Sin coincidencias para \"$searchQuery\"."
                                } else {
                                    "$totalHits coincidencias en ${articleMatches.size} secciones (sección ${activeMatchIdx + 1}/${articleMatches.size})"
                                },
                                color = ext.textMuted,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
            }
        }

        item {
            QuickSummaryCard(
                summary = summary,
                isLoading = isSummarizing,
                error = summaryError,
                onGenerate = onGenerateSummary
            )
        }

        item {
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(1.dp, ext.border),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(
                        text = "${article.paper.topic} · ${article.paper.year}",
                        color = ext.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = article.displayTitle,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold
                    )
                    if (article.paper.authors.isNotEmpty()) {
                        Text(
                            text = article.paper.authors.joinToString(", "),
                            color = ext.textMuted,
                            fontSize = 12.sp
                        )
                    }
                }
            }
        }

        itemsIndexed(article.sections) { idx, section ->
            val isFocusedMatch = articleMatches.getOrNull(activeMatchIdx)?.sectionIndex == idx
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                border = BorderStroke(
                    1.dp,
                    if (isFocusedMatch) MaterialTheme.colorScheme.primary else ext.border
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        text = buildHighlightedText(section.heading, searchQuery, highlightBg, highlightFg),
                        fontWeight = FontWeight.Bold,
                        fontSize = (fontSizeSp + 1).sp
                    )
                    Text(
                        text = buildHighlightedText(section.body, searchQuery, highlightBg, highlightFg),
                        color = ext.textMuted,
                        fontSize = fontSizeSp.sp,
                        lineHeight = (fontSizeSp + 7).sp
                    )
                }
            }
        }
    }

    if (showOutline) {
        ArticleOutlineSheet(
            paperTitle = article.displayTitle,
            sections = article.sections,
            onSelectSection = { sectionIdx ->
                scope.launch { listState.animateScrollToItem(sectionIdx + 3) }
            },
            onDismiss = { showOutline = false }
        )
    }
}

private fun buildHighlightedText(
    text: String,
    query: String,
    highlightBg: Color,
    highlightFg: Color
): AnnotatedString {
    val ranges = ReaderSearchEngine.findMatchRanges(text, query)
    if (ranges.isEmpty()) return AnnotatedString(text)
    return buildAnnotatedString {
        append(text)
        ranges.forEach { range ->
            addStyle(
                style = SpanStyle(
                    background = highlightBg,
                    color = highlightFg,
                    fontWeight = FontWeight.Bold
                ),
                start = range.first,
                end = range.last + 1
            )
        }
    }
}

@Composable
private fun PdfToolChip(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    active: Boolean,
    onClick: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(999.dp),
        color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
        border = BorderStroke(
            1.dp,
            if (active) MaterialTheme.colorScheme.primary else ext.border
        )
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (active) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(15.dp)
            )
            Text(
                text = label,
                color = if (active) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium
            )
        }
    }
}
