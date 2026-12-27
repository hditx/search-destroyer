package com.paperpulse.data.local

import android.content.Context
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.paperpulse.BuildConfig
import com.paperpulse.domain.SecurityUtils
import com.paperpulse.domain.model.AppSettings
import com.paperpulse.domain.model.ThemeMode
import com.paperpulse.domain.model.ThemePalette
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map

private val Context.settingsDataStore by preferencesDataStore(name = "paperpulse_settings")

class SettingsStore(private val context: Context) {
    private object Keys {
        val PALETTE = stringPreferencesKey("theme_palette")
        val MODE = stringPreferencesKey("theme_mode")
        val BACKEND_URL = stringPreferencesKey("backend_base_url")
        val AUTO_DOWNLOAD = booleanPreferencesKey("auto_download_on_save")
        val WIFI_ONLY = booleanPreferencesKey("wifi_only_downloads")
        val AUTO_HIDE_READER_BARS = booleanPreferencesKey("auto_hide_reader_bars")
        val SHOW_PDF_PAGE_BUTTONS = booleanPreferencesKey("show_pdf_page_buttons")
        val SHOW_PAGE_INDICATOR_ON_FLIP = booleanPreferencesKey("show_page_indicator_on_flip")
        val DEV_BYPASS_LOGIN = booleanPreferencesKey("dev_bypass_login")
        val DEV_USER_ID = stringPreferencesKey("dev_user_id")
    }

    val settingsFlow: Flow<AppSettings> = context.settingsDataStore.data.map { prefs ->
        val palette = prefs[Keys.PALETTE]
            ?.let { runCatching { ThemePalette.valueOf(it) }.getOrNull() }
            ?: ThemePalette.AMETHYST
        val mode = prefs[Keys.MODE]
            ?.let { runCatching { ThemeMode.valueOf(it) }.getOrNull() }
            ?: ThemeMode.DARK
        AppSettings(
            palette = palette,
            themeMode = mode,
            backendBaseUrl = prefs[Keys.BACKEND_URL] ?: "http://10.0.2.2:8080",
            autoDownloadOnSave = prefs[Keys.AUTO_DOWNLOAD] ?: true,
            wifiOnlyDownloads = prefs[Keys.WIFI_ONLY] ?: false,
            autoHideReaderBars = prefs[Keys.AUTO_HIDE_READER_BARS] ?: true,
            showPdfPageButtons = prefs[Keys.SHOW_PDF_PAGE_BUTTONS] ?: false,
            showPageIndicatorOnFlip = prefs[Keys.SHOW_PAGE_INDICATOR_ON_FLIP] ?: true,
            devBypassLogin = BuildConfig.DEV_BYPASS_AUTH && (prefs[Keys.DEV_BYPASS_LOGIN] ?: true),
            devUserId = if (BuildConfig.DEV_BYPASS_AUTH) {
                prefs[Keys.DEV_USER_ID] ?: "dev-local-user"
            } else {
                ""
            }
        )
    }

    suspend fun current(): AppSettings = settingsFlow.first()

    suspend fun setPalette(palette: ThemePalette) {
        context.settingsDataStore.edit { it[Keys.PALETTE] = palette.name }
    }

    suspend fun setThemeMode(mode: ThemeMode) {
        context.settingsDataStore.edit { it[Keys.MODE] = mode.name }
    }

    suspend fun setBackendBaseUrl(url: String) {
        val cleaned = url.trim().trimEnd('/')
        if (SecurityUtils.isAllowedBackendUrl(cleaned)) {
            context.settingsDataStore.edit { it[Keys.BACKEND_URL] = cleaned }
        }
    }

    suspend fun setAutoDownloadOnSave(enabled: Boolean) {
        context.settingsDataStore.edit { it[Keys.AUTO_DOWNLOAD] = enabled }
    }

    suspend fun setWifiOnlyDownloads(enabled: Boolean) {
        context.settingsDataStore.edit { it[Keys.WIFI_ONLY] = enabled }
    }

    suspend fun setAutoHideReaderBars(enabled: Boolean) {
        context.settingsDataStore.edit { it[Keys.AUTO_HIDE_READER_BARS] = enabled }
    }

    suspend fun setShowPdfPageButtons(enabled: Boolean) {
        context.settingsDataStore.edit { it[Keys.SHOW_PDF_PAGE_BUTTONS] = enabled }
    }

    suspend fun setShowPageIndicatorOnFlip(enabled: Boolean) {
        context.settingsDataStore.edit { it[Keys.SHOW_PAGE_INDICATOR_ON_FLIP] = enabled }
    }

    suspend fun setDevBypassLogin(enabled: Boolean) {
        if (BuildConfig.DEV_BYPASS_AUTH) {
            context.settingsDataStore.edit { it[Keys.DEV_BYPASS_LOGIN] = enabled }
        }
    }

    suspend fun setDevUserId(userId: String) {
        if (!BuildConfig.DEV_BYPASS_AUTH) return
        val clean = userId.trim().filter { it.isLetterOrDigit() || it in "-_." }.take(64)
        if (clean.isNotEmpty() && !clean.contains("..")) {
            context.settingsDataStore.edit { it[Keys.DEV_USER_ID] = clean }
        }
    }
}
