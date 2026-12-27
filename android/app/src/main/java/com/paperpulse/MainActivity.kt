package com.paperpulse

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.ui.MainViewModel
import com.paperpulse.ui.screens.AuthScreen
import com.paperpulse.ui.screens.HomeScreen
import com.paperpulse.ui.screens.LibraryScreen
import com.paperpulse.ui.screens.ReaderScreen
import com.paperpulse.ui.screens.RecommendedScreen
import com.paperpulse.ui.screens.SearchScreen
import com.paperpulse.ui.screens.SettingsSheet
import com.paperpulse.ui.theme.PaperPulseTheme

private enum class AppTab(val route: String, val label: String, val icon: ImageVector) {
    HOME("home", "Inicio", Icons.Outlined.Home),
    SEARCH("search", "Buscar", Icons.Outlined.Search),
    RECOMMENDED("recommended", "Para ti", Icons.Outlined.AutoAwesome),
    LIBRARY("library", "Biblioteca", Icons.Outlined.BookmarkBorder)
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val app = application as PaperPulseApp
        setContent {
            val vm: MainViewModel = viewModel(
                factory = MainViewModel.Factory(
                    app.repository,
                    app.settingsStore,
                    app.authTokenStore,
                    app.api
                )
            )
            PaperPulseRoot(vm)
        }
    }
}

@Composable
private fun PaperPulseRoot(vm: MainViewModel) {
    val settings by vm.settings.collectAsStateWithLifecycle()
    val authSession by vm.authSession.collectAsStateWithLifecycle()
    val authUiState by vm.authUiState.collectAsStateWithLifecycle()
    val homeState by vm.homeState.collectAsStateWithLifecycle()
    val searchState by vm.searchState.collectAsStateWithLifecycle()
    val recState by vm.recommendationsState.collectAsStateWithLifecycle()
    val libraryItems by vm.libraryItems.collectAsStateWithLifecycle()
    val libraryMap by vm.libraryMap.collectAsStateWithLifecycle()
    val collections by vm.collections.collectAsStateWithLifecycle()
    val readerState by vm.readerState.collectAsStateWithLifecycle()
    val activePaperNotes by vm.activePaperNotes.collectAsStateWithLifecycle()
    val cacheBytes by vm.offlineCacheBytes.collectAsStateWithLifecycle()

    val canEnterApp = authSession != null || (BuildConfig.DEV_BYPASS_AUTH && settings.devBypassLogin)

    PaperPulseTheme(
        palette = settings.palette,
        themeMode = settings.themeMode
    ) {
        if (!canEnterApp) {
            AuthScreen(
                state = authUiState,
                onLogin = vm::login,
                onRegister = vm::register,
                onContinueDevBypass = { vm.setDevBypassLogin(true) }
            )
            return@PaperPulseTheme
        }

        val navController = rememberNavController()
        val backStack by navController.currentBackStackEntryAsState()
        val currentRoute = backStack?.destination?.route
        var showSettings by remember { mutableStateOf(false) }

        val openPaper: (Paper) -> Unit = { paper ->
            vm.openPaperInReader(paper)
            navController.navigate("reader")
        }

        Scaffold(
            bottomBar = {
                if (currentRoute != "reader") {
                    NavigationBar {
                        AppTab.entries.forEach { tab ->
                            NavigationBarItem(
                                selected = currentRoute == tab.route,
                                onClick = {
                                    if (tab == AppTab.RECOMMENDED) vm.refreshRecommendations()
                                    if (tab == AppTab.LIBRARY) vm.refreshCollections()
                                    navController.navigate(tab.route) {
                                        popUpTo(AppTab.HOME.route) { saveState = true }
                                        launchSingleTop = true
                                        restoreState = true
                                    }
                                },
                                icon = { Icon(tab.icon, contentDescription = tab.label) },
                                label = { Text(tab.label) }
                            )
                        }
                    }
                }
            }
        ) { innerPadding ->
            NavHost(
                navController = navController,
                startDestination = AppTab.HOME.route,
                modifier = Modifier.padding(innerPadding)
            ) {
                composable(AppTab.HOME.route) {
                    HomeScreen(
                        state = homeState,
                        topics = vm.topics,
                        topRecommendation = recState.bundle.items.firstOrNull(),
                        libraryMap = libraryMap,
                        onTopicSelected = vm::selectHomeTopic,
                        onRefresh = vm::refreshHome,
                        onLoadMore = vm::loadMoreHome,
                        onOpenSearch = { navController.navigate(AppTab.SEARCH.route) },
                        onOpenSettings = {
                            vm.refreshCacheSize()
                            showSettings = true
                        },
                        onOpenPaper = openPaper,
                        onToggleSave = vm::toggleSavePaper
                    )
                }

                composable(AppTab.SEARCH.route) {
                    SearchScreen(
                        state = searchState,
                        topics = vm.topics,
                        libraryMap = libraryMap,
                        onQueryChange = vm::updateSearchQuery,
                        onToggleAdvanced = vm::toggleAdvancedSearch,
                        onTopicChange = vm::updateSearchTopic,
                        onAuthorChange = vm::updateSearchAuthor,
                        onYearFromChange = vm::updateSearchYearFrom,
                        onFormatChange = vm::updateSearchFormat,
                        onClearAdvanced = vm::clearAdvancedFilters,
                        onSearch = vm::runSearch,
                        onLoadMore = vm::loadMoreSearch,
                        onOpenPaper = openPaper,
                        onToggleSave = vm::toggleSavePaper
                    )
                }

                composable(AppTab.RECOMMENDED.route) {
                    RecommendedScreen(
                        state = recState,
                        availableInterests = vm.availableInterests,
                        libraryMap = libraryMap,
                        onOpenPaper = openPaper,
                        onToggleSave = vm::toggleSavePaper,
                        onDismissRecommendation = vm::dismissRecommendation,
                        onSaveInterests = vm::updateManualInterests
                    )
                }

                composable(AppTab.LIBRARY.route) {
                    LibraryScreen(
                        items = libraryItems,
                        collections = collections,
                        onOpenPaper = openPaper,
                        onChangeStatus = { paper, status -> vm.updateLibraryStatus(paper, status) },
                        onDownloadOffline = vm::downloadPaperOfflineNow,
                        onRemove = vm::removeFromLibrary,
                        onCreateCollection = vm::createCollection,
                        onDeleteCollection = vm::deleteCollection,
                        onTogglePaperInCollection = vm::togglePaperInCollection
                    )
                }

                composable("reader") {
                    ReaderScreen(
                        state = readerState,
                        settings = settings,
                        libraryMap = libraryMap,
                        notes = activePaperNotes,
                        onBack = { navController.popBackStack() },
                        onOpenSettings = {
                            vm.refreshCacheSize()
                            showSettings = true
                        },
                        onMarkRead = { paper ->
                            val current = libraryMap[paper.id]?.status
                            val next = if (current == ReadingStatus.READ) ReadingStatus.READING else ReadingStatus.READ
                            vm.updateLibraryStatus(paper, next)
                        },
                        onUpdatePageProgress = { paper, page, total ->
                            val pct = ((page.toFloat() / total.coerceAtLeast(1)) * 100).toInt().coerceIn(0, 100)
                            val status = if (pct >= 100) ReadingStatus.READ else ReadingStatus.READING
                            vm.updateLibraryStatus(
                                paper = paper,
                                status = status,
                                progressPct = pct,
                                currentPage = page,
                                totalPages = total
                            )
                        },
                        onAdjustFont = vm::adjustReaderFontSize,
                        onToggleWebView = vm::toggleReaderWebView,
                        onToggleTranslate = vm::toggleSpanishTranslation,
                        onRetryExtract = vm::reloadExtractedArticle,
                        onGenerateSummary = vm::generateSummaryForActivePaper,
                        onCreateNote = vm::createNoteForActivePaper,
                        onDeleteNote = vm::deleteNoteForActivePaper
                    )
                }
            }
        }

        if (showSettings) {
            SettingsSheet(
                settings = settings,
                authSession = authSession,
                offlineCacheBytes = cacheBytes,
                onDismiss = { showSettings = false },
                onLogout = vm::logout,
                onPaletteChange = vm::setPalette,
                onThemeModeChange = vm::setThemeMode,
                onAutoHideReaderBarsChange = vm::setAutoHideReaderBars,
                onShowPdfPageButtonsChange = vm::setShowPdfPageButtons,
                onShowPageIndicatorOnFlipChange = vm::setShowPageIndicatorOnFlip,
                onDevBypassLoginChange = vm::setDevBypassLogin,
                onDevUserIdSave = vm::setDevUserId,
                onAutoDownloadChange = vm::setAutoDownload,
                onWifiOnlyChange = vm::setWifiOnly,
                onBackendUrlSave = vm::setBackendUrl,
                onClearReadCache = vm::clearReadOfflineCache
            )
        }
    }
}
