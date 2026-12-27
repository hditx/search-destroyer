package com.paperpulse.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.BuildConfig
import com.paperpulse.data.local.AuthSession
import com.paperpulse.domain.model.AppSettings
import com.paperpulse.domain.model.ThemeMode
import com.paperpulse.domain.model.ThemePalette
import com.paperpulse.ui.components.TopicFilterChip
import com.paperpulse.ui.theme.PaperPulseTheme

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsSheet(
    settings: AppSettings,
    authSession: AuthSession?,
    offlineCacheBytes: Long,
    onDismiss: () -> Unit,
    onLogout: () -> Unit,
    onPaletteChange: (ThemePalette) -> Unit,
    onThemeModeChange: (ThemeMode) -> Unit,
    onAutoHideReaderBarsChange: (Boolean) -> Unit,
    onShowPdfPageButtonsChange: (Boolean) -> Unit,
    onShowPageIndicatorOnFlipChange: (Boolean) -> Unit,
    onDevBypassLoginChange: (Boolean) -> Unit,
    onDevUserIdSave: (String) -> Unit,
    onAutoDownloadChange: (Boolean) -> Unit,
    onWifiOnlyChange: (Boolean) -> Unit,
    onBackendUrlSave: (String) -> Unit,
    onClearReadCache: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    var urlInput by remember(settings.backendBaseUrl) { mutableStateOf(settings.backendBaseUrl) }
    var devUserInput by remember(settings.devUserId) { mutableStateOf(settings.devUserId) }
    val cacheMb = "%.1f MB".format(offlineCacheBytes / (1024.0 * 1024.0))

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Text(
                text = "Apariencia y Modo Offline",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )

            if (authSession != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = authSession.displayName.ifBlank { "Cuenta activa" },
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 13.sp
                        )
                        Text(
                            text = authSession.email,
                            color = ext.textMuted,
                            fontSize = 12.sp
                        )
                    }
                    OutlinedButton(onClick = {
                        onLogout()
                        onDismiss()
                    }) {
                        Text("Cerrar sesión", fontSize = 12.sp)
                    }
                }
                HorizontalDivider(color = ext.border)
            }

            // Purple Palette Switcher: Amatista <-> Ciruela Intenso
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Paleta de color", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ThemePalette.entries.forEach { palette ->
                        TopicFilterChip(
                            label = palette.displayName,
                            selected = settings.palette == palette,
                            onClick = { onPaletteChange(palette) }
                        )
                    }
                }
            }

            // Light / Dark / System Mode
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Modo de brillo", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ThemeMode.entries.forEach { mode ->
                        TopicFilterChip(
                            label = mode.displayName,
                            selected = settings.themeMode == mode,
                            onClick = { onThemeModeChange(mode) }
                        )
                    }
                }
            }

            HorizontalDivider(color = ext.border)

            // Reader Preferences
            Text("Lector de PDF", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Ocultar barras automáticamente", fontSize = 13.sp)
                    Text(
                        "Esconde el banner superior/inferior si no lo usas (toca la pantalla para mostrarlo).",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                Switch(
                    checked = settings.autoHideReaderBars,
                    onCheckedChange = onAutoHideReaderBarsChange
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Indicador de página al entrar y cambiar", fontSize = 13.sp)
                    Text(
                        "Muestra aparte en qué página estás y el total al abrir el PDF y al cambiar de página.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                Switch(
                    checked = settings.showPageIndicatorOnFlip,
                    onCheckedChange = onShowPageIndicatorOnFlipChange
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Botones para cambiar de página (◀ ▶)", fontSize = 13.sp)
                    Text(
                        "Desactivado por defecto: desliza con el dedo para pasar página.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                Switch(
                    checked = settings.showPdfPageButtons,
                    onCheckedChange = onShowPdfPageButtonsChange
                )
            }

            HorizontalDivider(color = ext.border)

            // Offline Background Download Settings
            Text("Guardado en segundo plano (Offline)", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Descargar al guardar en 'Por leer'", fontSize = 13.sp)
                    Text(
                        "Descarga el PDF o extrae el contenido HTML automáticamente.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                Switch(
                    checked = settings.autoDownloadOnSave,
                    onCheckedChange = onAutoDownloadChange
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Solo con Wi-Fi", fontSize = 13.sp)
                    Text(
                        "Evita descargar PDFs pesados usando datos móviles.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                Switch(
                    checked = settings.wifiOnlyDownloads,
                    onCheckedChange = onWifiOnlyChange
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Caché offline ocupada: $cacheMb", color = ext.textMuted, fontSize = 12.sp)
                OutlinedButton(onClick = onClearReadCache) {
                    Text("Limpiar leídos", fontSize = 12.sp)
                }
            }

            // Developer Mode section (strictly compiled only into the 'dev' productFlavor)
            if (BuildConfig.DEV_BYPASS_AUTH) {
                HorizontalDivider(color = ext.border)
                Text(
                    text = "Modo Desarrollador (solo build dev)",
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 13.sp,
                    color = MaterialTheme.colorScheme.primary
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Saltar pantalla de login", fontSize = 13.sp)
                        Text(
                            "Entra directo con usuario local dev sin autenticarte.",
                            color = ext.textMuted,
                            fontSize = 12.sp
                        )
                    }
                    Switch(
                        checked = settings.devBypassLogin,
                        onCheckedChange = onDevBypassLoginChange
                    )
                }

                OutlinedTextField(
                    value = devUserInput,
                    onValueChange = { devUserInput = it },
                    label = { Text("Usuario dev (header X-Dev-User)", fontSize = 12.sp) },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                )
            }

            HorizontalDivider(color = ext.border)

            // Rust Backend URL
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("URL del Backend Rust", fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                OutlinedTextField(
                    value = urlInput,
                    onValueChange = { urlInput = it },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                )
                Button(
                    onClick = {
                        if (BuildConfig.DEV_BYPASS_AUTH) {
                            onDevUserIdSave(devUserInput)
                        }
                        onBackendUrlSave(urlInput)
                        onDismiss()
                    },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Guardar configuración")
                }
            }
        }
    }
}
