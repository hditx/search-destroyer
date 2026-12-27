package com.paperpulse.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import com.paperpulse.domain.model.ThemeMode
import com.paperpulse.domain.model.ThemePalette

@Immutable
data class PaperPulseExtendedColors(
    val surfaceSoft: Color,
    val border: Color,
    val accent: Color,
    val textMuted: Color,
    val success: Color,
    val warning: Color,
    val badgePdfBg: Color,
    val badgePdfText: Color,
    val badgeHtmlBg: Color,
    val badgeHtmlText: Color
)

private val AmethystLightColors = lightColorScheme(
    primary = Color(0xFF6D28D9),
    onPrimary = Color(0xFFFFFFFF),
    secondary = Color(0xFF8B5CF6),
    onSecondary = Color(0xFFFFFFFF),
    background = Color(0xFFF8F7FC),
    onBackground = Color(0xFF1A1329),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF1A1329),
    surfaceVariant = Color(0xFFF1ECFE),
    onSurfaceVariant = Color(0xFF635A7A),
    outline = Color(0xFFE4DDF5)
)

private val AmethystLightExtended = PaperPulseExtendedColors(
    surfaceSoft = Color(0xFFF1ECFE),
    border = Color(0xFFE4DDF5),
    accent = Color(0xFF8B5CF6),
    textMuted = Color(0xFF635A7A),
    success = Color(0xFF059669),
    warning = Color(0xFFD97706),
    badgePdfBg = Color(0xFFEDE9FE),
    badgePdfText = Color(0xFF5B21B6),
    badgeHtmlBg = Color(0xFFE0F2FE),
    badgeHtmlText = Color(0xFF0369A1)
)

private val AmethystDarkColors = darkColorScheme(
    primary = Color(0xFF8B5CF6),
    onPrimary = Color(0xFFFFFFFF),
    secondary = Color(0xFFA78BFA),
    onSecondary = Color(0xFF140E24),
    background = Color(0xFF0E0B16),
    onBackground = Color(0xFFF3F0FA),
    surface = Color(0xFF171226),
    onSurface = Color(0xFFF3F0FA),
    surfaceVariant = Color(0xFF221A38),
    onSurfaceVariant = Color(0xFFA79EC2),
    outline = Color(0xFF2E244A)
)

private val AmethystDarkExtended = PaperPulseExtendedColors(
    surfaceSoft = Color(0xFF221A38),
    border = Color(0xFF2E244A),
    accent = Color(0xFFA78BFA),
    textMuted = Color(0xFFA79EC2),
    success = Color(0xFF34D399),
    warning = Color(0xFFFBBF24),
    badgePdfBg = Color(0xFF2E1F54),
    badgePdfText = Color(0xFFD8B4FE),
    badgeHtmlBg = Color(0xFF162C3D),
    badgeHtmlText = Color(0xFF7DD3FC)
)

private val PlumLightColors = lightColorScheme(
    primary = Color(0xFF9333EA),
    onPrimary = Color(0xFFFFFFFF),
    secondary = Color(0xFFC026D3),
    onSecondary = Color(0xFFFFFFFF),
    background = Color(0xFFFBF7FC),
    onBackground = Color(0xFF211129),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF211129),
    surfaceVariant = Color(0xFFF7EBFD),
    onSurfaceVariant = Color(0xFF6E587A),
    outline = Color(0xFFEADAF2)
)

private val PlumLightExtended = PaperPulseExtendedColors(
    surfaceSoft = Color(0xFFF7EBFD),
    border = Color(0xFFEADAF2),
    accent = Color(0xFFC026D3),
    textMuted = Color(0xFF6E587A),
    success = Color(0xFF0D9488),
    warning = Color(0xFFEA580C),
    badgePdfBg = Color(0xFFF3E8FF),
    badgePdfText = Color(0xFF7E22CE),
    badgeHtmlBg = Color(0xFFFEF3C7),
    badgeHtmlText = Color(0xFFB45309)
)

private val PlumDarkColors = darkColorScheme(
    primary = Color(0xFFC084FC),
    onPrimary = Color(0xFF190A24),
    secondary = Color(0xFFE879F9),
    onSecondary = Color(0xFF190A24),
    background = Color(0xFF120A17),
    onBackground = Color(0xFFFAF5FF),
    surface = Color(0xFF1C1124),
    onSurface = Color(0xFFFAF5FF),
    surfaceVariant = Color(0xFF2A1936),
    onSurfaceVariant = Color(0xFFBCA4CC),
    outline = Color(0xFF3C254D)
)

private val PlumDarkExtended = PaperPulseExtendedColors(
    surfaceSoft = Color(0xFF2A1936),
    border = Color(0xFF3C254D),
    accent = Color(0xFFE879F9),
    textMuted = Color(0xFFBCA4CC),
    success = Color(0xFF2DD4BF),
    warning = Color(0xFFFB923C),
    badgePdfBg = Color(0xFF3B1D54),
    badgePdfText = Color(0xFFE9D5FF),
    badgeHtmlBg = Color(0xFF3D2714),
    badgeHtmlText = Color(0xFFFCD34D)
)

val LocalPaperPulseColors = staticCompositionLocalOf { AmethystDarkExtended }

object PaperPulseTheme {
    val extended: PaperPulseExtendedColors
        @Composable get() = LocalPaperPulseColors.current
}

@Composable
fun PaperPulseTheme(
    palette: ThemePalette = ThemePalette.AMETHYST,
    themeMode: ThemeMode = ThemeMode.DARK,
    content: @Composable () -> Unit
) {
    val isDark = when (themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }

    val (scheme, extended) = when (palette) {
        ThemePalette.AMETHYST -> if (isDark) {
            AmethystDarkColors to AmethystDarkExtended
        } else {
            AmethystLightColors to AmethystLightExtended
        }

        ThemePalette.PLUM -> if (isDark) {
            PlumDarkColors to PlumDarkExtended
        } else {
            PlumLightColors to PlumLightExtended
        }
    }

    CompositionLocalProvider(LocalPaperPulseColors provides extended) {
        MaterialTheme(
            colorScheme = scheme,
            content = content
        )
    }
}
