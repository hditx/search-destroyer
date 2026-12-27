package com.paperpulse.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.paperpulse.data.local.AuthSession
import com.paperpulse.data.local.AuthTokenStore
import com.paperpulse.data.local.SettingsStore
import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.AppSettings
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperCollection
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.domain.model.PaperNote
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.RecommendationItem
import com.paperpulse.domain.model.RecommendationsBundle
import com.paperpulse.domain.model.ResolvedPaperContent
import com.paperpulse.domain.model.ThemeMode
import com.paperpulse.domain.model.ThemePalette
import com.paperpulse.domain.repository.PaperRepository
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class HomeUiState(
    val selectedTopic: String = "Todos",
    val papers: List<Paper> = emptyList(),
    val nextCursor: String? = null,
    val isLoading: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null
)

data class SearchUiState(
    val query: String = "",
    val isAdvancedOpen: Boolean = false,
    val selectedTopic: String = "Todos",
    val authorFilter: String = "",
    val yearFromFilter: String = "",
    val formatFilter: PaperFormat? = null,
    val results: List<Paper> = emptyList(),
    val nextCursor: String? = null,
    val hasSearched: Boolean = false,
    val isLoading: Boolean = false,
    val isLoadingMore: Boolean = false,
    val error: String? = null
) {
    val activeAdvancedFilterCount: Int
        get() {
            var count = 0
            if (selectedTopic != "Todos") count++
            if (formatFilter != null) count++
            if (authorFilter.isNotBlank()) count++
            if (yearFromFilter.isNotBlank()) count++
            return count
        }
}

data class RecommendationsUiState(
    val bundle: RecommendationsBundle = RecommendationsBundle(),
    val isLoading: Boolean = false,
    val error: String? = null
)

data class ReaderUiState(
    val isLoading: Boolean = false,
    val content: ResolvedPaperContent? = null,
    val translatedContent: ResolvedPaperContent.OfflineArticle? = null,
    val pdfPageIndex: PdfPageIndex? = null,
    val isIndexingPdf: Boolean = false,
    val summary: PaperSummary? = null,
    val isSummarizing: Boolean = false,
    val summaryError: String? = null,
    val showingTranslation: Boolean = false,
    val isTranslating: Boolean = false,
    val translationError: String? = null,
    val error: String? = null,
    val fontSizeSp: Int = 15,
    val showWebView: Boolean = false
) {
    val activeContent: ResolvedPaperContent?
        get() = if (showingTranslation && translatedContent != null) translatedContent else content
}

data class AuthUiState(
    val isLoading: Boolean = false,
    val error: String? = null
)

class MainViewModel(
    private val repository: PaperRepository,
    private val settingsStore: SettingsStore,
    private val authTokenStore: AuthTokenStore,
    private val api: PaperPulseApi
) : ViewModel() {

    val topics = listOf("Todos", "Arquitecturas Paralelas", "Psicología", "Sociología", "Marketing")

    val availableInterests = listOf(
        "Arquitecturas Paralelas",
        "Marketing",
        "Psicología",
        "Sociología",
        "Inteligencia Artificial",
        "Ingeniería de Software",
        "Economía y Negocios",
        "Educación",
        "Salud y Medicina",
        "Ciencias Exactas"
    )

    val settings: StateFlow<AppSettings> = settingsStore.settingsFlow
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), AppSettings())

    val authSession: StateFlow<AuthSession?> = authTokenStore.sessionFlow
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), null)

    private val _authUiState = MutableStateFlow(AuthUiState())
    val authUiState: StateFlow<AuthUiState> = _authUiState.asStateFlow()

    val libraryItems: StateFlow<List<LibraryItem>> = repository.observeLibrary(null)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    val libraryMap: StateFlow<Map<String, LibraryItem>> = repository.observeLibraryMap()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyMap())

    val collections: StateFlow<List<PaperCollection>> = repository.observeCollections()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    private val _homeState = MutableStateFlow(HomeUiState())
    val homeState: StateFlow<HomeUiState> = _homeState.asStateFlow()

    private val _searchState = MutableStateFlow(SearchUiState())
    val searchState: StateFlow<SearchUiState> = _searchState.asStateFlow()

    private val _recommendationsState = MutableStateFlow(RecommendationsUiState())
    val recommendationsState: StateFlow<RecommendationsUiState> = _recommendationsState.asStateFlow()

    private val _readerState = MutableStateFlow(ReaderUiState())
    val readerState: StateFlow<ReaderUiState> = _readerState.asStateFlow()

    private val _activePaperId = MutableStateFlow<String?>(null)

    @OptIn(ExperimentalCoroutinesApi::class)
    val activePaperNotes: StateFlow<List<PaperNote>> = _activePaperId
        .flatMapLatest { pid ->
            if (pid == null) flowOf(emptyList()) else repository.observePaperNotes(pid)
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    private val _offlineCacheBytes = MutableStateFlow(0L)
    val offlineCacheBytes: StateFlow<Long> = _offlineCacheBytes.asStateFlow()

    init {
        refreshHome()
        refreshRecommendations()
        refreshCollections()
        refreshCacheSize()
    }

    fun selectHomeTopic(topic: String) {
        _homeState.update { it.copy(selectedTopic = topic) }
        refreshHome()
    }

    fun refreshHome() {
        viewModelScope.launch {
            _homeState.update { it.copy(isLoading = true, isLoadingMore = false, error = null) }
            val topic = _homeState.value.selectedTopic.takeUnless { it == "Todos" }
            repository.fetchRecentPapers(topic = topic, cursor = null)
                .onSuccess { page ->
                    _homeState.update {
                        it.copy(
                            papers = page.items,
                            nextCursor = page.nextCursor,
                            isLoading = false,
                            error = null
                        )
                    }
                }
                .onFailure { err ->
                    _homeState.update {
                        it.copy(
                            isLoading = false,
                            error = err.message ?: "No se pudo conectar al backend Rust"
                        )
                    }
                }
        }
    }

    fun loadMoreHome() {
        val current = _homeState.value
        val cursor = current.nextCursor ?: return
        if (current.isLoading || current.isLoadingMore) return
        viewModelScope.launch {
            _homeState.update { it.copy(isLoadingMore = true) }
            val topic = current.selectedTopic.takeUnless { it == "Todos" }
            repository.fetchRecentPapers(topic = topic, cursor = cursor)
                .onSuccess { page ->
                    val existingIds = current.papers.map { it.id }.toHashSet()
                    val merged = current.papers + page.items.filter { existingIds.add(it.id) }
                    _homeState.update {
                        it.copy(
                            papers = merged,
                            nextCursor = page.nextCursor,
                            isLoadingMore = false
                        )
                    }
                }
                .onFailure {
                    _homeState.update { it.copy(isLoadingMore = false) }
                }
        }
    }

    fun updateSearchQuery(query: String) {
        _searchState.update {
            it.copy(query = SecurityUtils.sanitizeSearchInput(query, SecurityUtils.MAX_SEARCH_QUERY_LEN))
        }
    }

    fun toggleAdvancedSearch() {
        _searchState.update { it.copy(isAdvancedOpen = !it.isAdvancedOpen) }
    }

    fun updateSearchTopic(topic: String) {
        _searchState.update { it.copy(selectedTopic = topic) }
    }

    fun updateSearchAuthor(author: String) {
        _searchState.update {
            it.copy(authorFilter = SecurityUtils.sanitizeSearchInput(author, SecurityUtils.MAX_AUTHOR_LEN))
        }
    }

    fun updateSearchYearFrom(year: String) {
        val digitsOnly = year.filter { it.isDigit() }.take(4)
        _searchState.update { it.copy(yearFromFilter = digitsOnly) }
    }

    fun updateSearchFormat(format: PaperFormat?) {
        _searchState.update { it.copy(formatFilter = format) }
    }

    fun clearAdvancedFilters() {
        _searchState.update {
            it.copy(
                selectedTopic = "Todos",
                authorFilter = "",
                yearFromFilter = "",
                formatFilter = null
            )
        }
        if (_searchState.value.query.isNotBlank()) runSearch()
    }

    fun runSearch() {
        val current = _searchState.value
        val trimmedQuery = current.query.trim()
        if (trimmedQuery.isEmpty()) return
        viewModelScope.launch {
            _searchState.update {
                it.copy(isLoading = true, isLoadingMore = false, error = null, hasSearched = true)
            }
            val topic = current.selectedTopic.takeUnless { it == "Todos" }
            val author = current.authorFilter.trim().takeIf { it.isNotEmpty() }
            val yearFrom = current.yearFromFilter.toIntOrNull()
            repository.searchPapers(
                query = trimmedQuery,
                topic = topic,
                author = author,
                yearFrom = yearFrom,
                format = current.formatFilter,
                cursor = null
            )
                .onSuccess { page ->
                    _searchState.update {
                        it.copy(
                            results = page.items,
                            nextCursor = page.nextCursor,
                            isLoading = false,
                            error = null
                        )
                    }
                }
                .onFailure { err ->
                    _searchState.update {
                        it.copy(isLoading = false, error = err.message ?: "Error en búsqueda")
                    }
                }
        }
    }

    fun loadMoreSearch() {
        val current = _searchState.value
        val cursor = current.nextCursor ?: return
        val trimmedQuery = current.query.trim()
        if (trimmedQuery.isEmpty() || current.isLoading || current.isLoadingMore) return
        viewModelScope.launch {
            _searchState.update { it.copy(isLoadingMore = true) }
            val topic = current.selectedTopic.takeUnless { it == "Todos" }
            val author = current.authorFilter.trim().takeIf { it.isNotEmpty() }
            val yearFrom = current.yearFromFilter.toIntOrNull()
            repository.searchPapers(
                query = trimmedQuery,
                topic = topic,
                author = author,
                yearFrom = yearFrom,
                format = current.formatFilter,
                cursor = cursor
            )
                .onSuccess { page ->
                    val existingIds = current.results.map { it.id }.toHashSet()
                    val merged = current.results + page.items.filter { existingIds.add(it.id) }
                    _searchState.update {
                        it.copy(
                            results = merged,
                            nextCursor = page.nextCursor,
                            isLoadingMore = false
                        )
                    }
                }
                .onFailure {
                    _searchState.update { it.copy(isLoadingMore = false) }
                }
        }
    }

    fun refreshRecommendations() {
        viewModelScope.launch {
            _recommendationsState.update { it.copy(isLoading = true, error = null) }
            repository.fetchRecommendations()
                .onSuccess { bundle ->
                    _recommendationsState.update { it.copy(bundle = bundle, isLoading = false) }
                }
                .onFailure { err ->
                    _recommendationsState.update {
                        it.copy(isLoading = false, error = err.message ?: "Sin recomendaciones aún")
                    }
                }
        }
    }

    fun dismissRecommendation(rec: RecommendationItem) {
        // Optimistic removal from current list for immediate visual feedback
        _recommendationsState.update { current ->
            current.copy(
                bundle = current.bundle.copy(
                    items = current.bundle.items.filterNot { it.paper.id == rec.paper.id }
                )
            )
        }
        viewModelScope.launch {
            repository.dismissRecommendation(
                paperId = rec.paper.id,
                topic = rec.reasonTopic
            ).onSuccess { updatedProfile ->
                _recommendationsState.update { current ->
                    current.copy(bundle = current.bundle.copy(topicProfile = updatedProfile))
                }
                refreshRecommendations()
            }
        }
    }

    fun updateManualInterests(selectedTopics: List<String>) {
        if (selectedTopics.isEmpty()) return
        viewModelScope.launch {
            _recommendationsState.update { it.copy(isLoading = true, error = null) }
            repository.updateManualInterests(selectedTopics)
                .onSuccess { updatedProfile ->
                    _recommendationsState.update { current ->
                        current.copy(bundle = current.bundle.copy(topicProfile = updatedProfile))
                    }
                    refreshRecommendations()
                }
                .onFailure { err ->
                    _recommendationsState.update {
                        it.copy(isLoading = false, error = err.message ?: "No se pudieron actualizar tus intereses")
                    }
                }
        }
    }

    fun toggleSavePaper(paper: Paper) {
        viewModelScope.launch {
            val existing = libraryMap.value[paper.id]
            if (existing == null) {
                repository.savePaperToLibrary(
                    paper = paper,
                    status = ReadingStatus.TO_READ,
                    triggerOfflineDownload = true
                )
            } else if (existing.status == ReadingStatus.TO_READ) {
                repository.removeFromLibrary(paper.id)
            } else {
                repository.savePaperToLibrary(
                    paper = paper,
                    status = ReadingStatus.TO_READ,
                    triggerOfflineDownload = false
                )
            }
            refreshCacheSize()
        }
    }

    fun updateLibraryStatus(
        paper: Paper,
        status: ReadingStatus,
        progressPct: Int? = null,
        currentPage: Int? = null,
        totalPages: Int? = null
    ) {
        viewModelScope.launch {
            repository.savePaperToLibrary(
                paper = paper,
                status = status,
                progressPct = progressPct,
                currentPage = currentPage,
                totalPages = totalPages,
                triggerOfflineDownload = true
            )
            refreshRecommendations()
            refreshCacheSize()
        }
    }

    fun removeFromLibrary(paperId: String) {
        viewModelScope.launch {
            repository.removeFromLibrary(paperId)
            refreshCacheSize()
        }
    }

    fun refreshCollections() {
        viewModelScope.launch {
            repository.refreshCollections()
        }
    }

    fun createCollection(name: String, description: String?, colorHex: String) {
        viewModelScope.launch {
            repository.createCollection(name = name, description = description, colorHex = colorHex)
        }
    }

    fun deleteCollection(collectionId: String) {
        viewModelScope.launch {
            repository.deleteCollection(collectionId)
        }
    }

    fun togglePaperInCollection(collectionId: String, paperId: String, included: Boolean) {
        viewModelScope.launch {
            repository.setPaperInCollection(collectionId, paperId, included)
        }
    }

    fun createNoteForActivePaper(
        kind: NoteKind,
        pageNumber: Int?,
        sectionHeading: String?,
        quoteText: String?,
        body: String?,
        colorHex: String?
    ) {
        val paperId = _activePaperId.value ?: return
        viewModelScope.launch {
            repository.createPaperNote(
                paperId = paperId,
                kind = kind,
                pageNumber = pageNumber,
                sectionHeading = sectionHeading,
                quoteText = quoteText,
                body = body,
                colorHex = colorHex
            )
        }
    }

    fun deleteNoteForActivePaper(noteId: String) {
        val paperId = _activePaperId.value ?: return
        viewModelScope.launch {
            repository.deletePaperNote(paperId, noteId)
        }
    }

    fun downloadPaperOfflineNow(paper: Paper) {
        viewModelScope.launch {
            repository.enqueueOfflineDownload(paper, settings.value.wifiOnlyDownloads)
        }
    }

    fun openPaperInReader(paper: Paper) {
        viewModelScope.launch {
            _activePaperId.value = paper.id
            _readerState.value = ReaderUiState(isLoading = true)
            launch { repository.refreshPaperNotes(paper.id) }
            launch {
                val cachedSummary = repository.getCachedSummary(paper.id, "es")
                if (cachedSummary != null) {
                    _readerState.update { it.copy(summary = cachedSummary) }
                }
            }
            repository.recordPaperView(paper)
            val existing = libraryMap.value[paper.id]
            if (existing == null || existing.status == ReadingStatus.TO_READ) {
                repository.savePaperToLibrary(
                    paper = paper,
                    status = ReadingStatus.READING,
                    progressPct = existing?.progressPct ?: 10,
                    triggerOfflineDownload = false
                )
            }

            repository.resolveContentForReader(paper.id, forceExtract = false)
                .onSuccess { resolved ->
                    _readerState.update {
                        it.copy(isLoading = false, content = resolved, error = null)
                    }
                    if (resolved is ResolvedPaperContent.LocalPdf) {
                        loadPdfPageIndex(paper.id)
                    }
                }
                .onFailure { err ->
                    _readerState.update {
                        it.copy(isLoading = false, error = err.message ?: "Error cargando paper")
                    }
                }
            refreshCacheSize()
        }
    }

    private fun loadPdfPageIndex(paperId: String) {
        viewModelScope.launch {
            _readerState.update { it.copy(isIndexingPdf = true) }
            repository.getPdfPageIndex(paperId)
                .onSuccess { idx ->
                    _readerState.update { it.copy(pdfPageIndex = idx, isIndexingPdf = false) }
                }
                .onFailure {
                    _readerState.update { it.copy(isIndexingPdf = false) }
                }
        }
    }

    fun generateSummaryForActivePaper(paperId: String) {
        if (_readerState.value.isSummarizing) return
        viewModelScope.launch {
            _readerState.update { it.copy(isSummarizing = true, summaryError = null) }
            repository.generateSummary(paperId, "es")
                .onSuccess { sum ->
                    _readerState.update {
                        it.copy(summary = sum, isSummarizing = false, summaryError = null)
                    }
                }
                .onFailure { err ->
                    _readerState.update {
                        it.copy(
                            isSummarizing = false,
                            summaryError = err.message ?: "No se pudo generar el resumen"
                        )
                    }
                }
        }
    }

    fun toggleSpanishTranslation(paperId: String) {
        val current = _readerState.value
        if (current.showingTranslation) {
            _readerState.update { it.copy(showingTranslation = false, showWebView = false, translationError = null) }
            return
        }
        if (current.translatedContent != null) {
            _readerState.update { it.copy(showingTranslation = true, showWebView = false, translationError = null) }
            return
        }

        viewModelScope.launch {
            _readerState.update { it.copy(isTranslating = true, translationError = null, showWebView = false) }
            repository.translatePaperToSpanish(paperId)
                .onSuccess { translated ->
                    _readerState.update {
                        it.copy(
                            isTranslating = false,
                            translatedContent = translated,
                            showingTranslation = true,
                            translationError = null
                        )
                    }
                }
                .onFailure { err ->
                    _readerState.update {
                        it.copy(
                            isTranslating = false,
                            translationError = err.message ?: "No se pudo traducir (verifica tu conexión)"
                        )
                    }
                }
        }
    }

    fun reloadExtractedArticle(paperId: String) {
        viewModelScope.launch {
            _readerState.update { it.copy(isLoading = true, showWebView = false, showingTranslation = false) }
            repository.resolveContentForReader(paperId, forceExtract = true)
                .onSuccess { resolved ->
                    _readerState.update { it.copy(isLoading = false, content = resolved, error = null) }
                }
                .onFailure { err ->
                    _readerState.update { it.copy(isLoading = false, error = err.message) }
                }
        }
    }

    fun adjustReaderFontSize(delta: Int) {
        _readerState.update { it.copy(fontSizeSp = (it.fontSizeSp + delta).coerceIn(12, 22)) }
    }

    fun toggleReaderWebView() {
        _readerState.update { it.copy(showWebView = !it.showWebView) }
    }

    fun setPalette(palette: ThemePalette) {
        viewModelScope.launch { settingsStore.setPalette(palette) }
    }

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch { settingsStore.setThemeMode(mode) }
    }

    fun setBackendUrl(url: String) {
        viewModelScope.launch {
            settingsStore.setBackendBaseUrl(url)
            refreshHome()
            refreshRecommendations()
        }
    }

    fun setAutoDownload(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setAutoDownloadOnSave(enabled) }
    }

    fun setWifiOnly(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setWifiOnlyDownloads(enabled) }
    }

    fun setAutoHideReaderBars(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setAutoHideReaderBars(enabled) }
    }

    fun setShowPdfPageButtons(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setShowPdfPageButtons(enabled) }
    }

    fun setShowPageIndicatorOnFlip(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setShowPageIndicatorOnFlip(enabled) }
    }

    fun setDevBypassLogin(enabled: Boolean) {
        viewModelScope.launch { settingsStore.setDevBypassLogin(enabled) }
    }

    fun setDevUserId(userId: String) {
        viewModelScope.launch { settingsStore.setDevUserId(userId) }
    }

    fun login(email: String, password: String) {
        viewModelScope.launch {
            _authUiState.value = AuthUiState(isLoading = true)
            runCatching { api.login(email, password) }
                .onSuccess { resp ->
                    authTokenStore.saveSession(
                        AuthSession(
                            accessToken = resp.accessToken,
                            refreshToken = resp.refreshToken,
                            userId = resp.user.id,
                            email = resp.user.email,
                            displayName = resp.user.displayName
                        )
                    )
                    _authUiState.value = AuthUiState(isLoading = false)
                    refreshHome()
                    refreshRecommendations()
                }
                .onFailure { err ->
                    _authUiState.value = AuthUiState(
                        isLoading = false,
                        error = err.message ?: "No se pudo iniciar sesión"
                    )
                }
        }
    }

    fun register(email: String, password: String, displayName: String) {
        viewModelScope.launch {
            _authUiState.value = AuthUiState(isLoading = true)
            runCatching { api.register(email, password, displayName) }
                .onSuccess { resp ->
                    authTokenStore.saveSession(
                        AuthSession(
                            accessToken = resp.accessToken,
                            refreshToken = resp.refreshToken,
                            userId = resp.user.id,
                            email = resp.user.email,
                            displayName = resp.user.displayName
                        )
                    )
                    _authUiState.value = AuthUiState(isLoading = false)
                    refreshHome()
                    refreshRecommendations()
                }
                .onFailure { err ->
                    _authUiState.value = AuthUiState(
                        isLoading = false,
                        error = err.message ?: "No se pudo crear la cuenta"
                    )
                }
        }
    }

    fun logout() {
        viewModelScope.launch {
            val currentRefresh = authTokenStore.current()?.refreshToken
            if (!currentRefresh.isNullOrBlank()) {
                api.logout(currentRefresh)
            }
            authTokenStore.clear()
        }
    }

    fun clearReadOfflineCache() {
        viewModelScope.launch {
            repository.clearReadOfflineCache()
            refreshCacheSize()
        }
    }

    fun refreshCacheSize() {
        viewModelScope.launch {
            _offlineCacheBytes.value = repository.computeOfflineCacheBytes()
        }
    }

    class Factory(
        private val repository: PaperRepository,
        private val settingsStore: SettingsStore,
        private val authTokenStore: AuthTokenStore,
        private val api: PaperPulseApi
    ) : ViewModelProvider.Factory {
        @Suppress("UNCHECKED_CAST")
        override fun <T : ViewModel> create(modelClass: Class<T>): T {
            return MainViewModel(repository, settingsStore, authTokenStore, api) as T
        }
    }
}
