package com.paperpulse.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.CloudDone
import androidx.compose.material.icons.outlined.Downloading
import androidx.compose.material.icons.outlined.FormatQuote
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.OfflineState
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.ui.screens.CitationSheet
import com.paperpulse.ui.theme.PaperPulseTheme

@Composable
fun FormatBadge(format: PaperFormat) {
    val ext = PaperPulseTheme.extended
    val (bg, fg, label) = if (format == PaperFormat.PDF) {
        Triple(ext.badgePdfBg, ext.badgePdfText, "PDF")
    } else {
        Triple(ext.badgeHtmlBg, ext.badgeHtmlText, "HTML")
    }
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(bg)
            .padding(horizontal = 8.dp, vertical = 2.dp)
    ) {
        Text(
            text = label,
            color = fg,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            fontFamily = FontFamily.Monospace
        )
    }
}

@Composable
fun OfflineStatusPill(state: OfflineState, progressPct: Int) {
    val ext = PaperPulseTheme.extended
    val (label, color) = when (state) {
        OfflineState.READY_PDF -> "Offline PDF ✓" to ext.success
        OfflineState.READY_ARTICLE -> "Offline Lectura ✓" to ext.success
        OfflineState.PARTIAL_OFFLINE -> "Resumen offline" to ext.warning
        OfflineState.QUEUED -> "En cola offline..." to ext.textMuted
        OfflineState.DOWNLOADING -> "Descargando $progressPct%" to MaterialTheme.colorScheme.primary
        OfflineState.FAILED -> "Error offline" to MaterialTheme.colorScheme.error
        OfflineState.NONE -> return
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Icon(
            imageVector = if (state.isAvailableOffline) Icons.Outlined.CloudDone else Icons.Outlined.Downloading,
            contentDescription = null,
            tint = color,
            modifier = Modifier.size(14.dp)
        )
        Text(
            text = label,
            color = color,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium
        )
    }
}

@Composable
fun StatusPill(status: ReadingStatus) {
    val ext = PaperPulseTheme.extended
    val (label, bg, fg) = when (status) {
        ReadingStatus.READ -> Triple("Leído ✓", ext.success.copy(alpha = 0.16f), ext.success)
        ReadingStatus.READING -> Triple("Leyendo", ext.warning.copy(alpha = 0.16f), ext.warning)
        ReadingStatus.TO_READ -> Triple("Por leer", ext.surfaceSoft, MaterialTheme.colorScheme.primary)
    }
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(bg)
            .padding(horizontal = 8.dp, vertical = 2.dp)
    ) {
        Text(text = label, color = fg, fontSize = 12.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
fun FieldAffinityTag(fieldLabel: String, modifier: Modifier = Modifier) {
    val ext = PaperPulseTheme.extended
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = ext.surfaceSoft,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)),
        modifier = modifier
    ) {
        Text(
            text = fieldLabel,
            color = MaterialTheme.colorScheme.primary,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 3.dp)
        )
    }
}

@Composable
fun SecondaryFieldAffinityTag(fieldLabel: String, modifier: Modifier = Modifier) {
    val ext = PaperPulseTheme.extended
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
        border = BorderStroke(1.dp, ext.border),
        modifier = modifier
    ) {
        Text(
            text = "+ $fieldLabel",
            color = ext.textMuted,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PaperCard(
    paper: Paper,
    libraryItem: LibraryItem?,
    onOpen: () -> Unit,
    onToggleSave: () -> Unit,
    modifier: Modifier = Modifier
) {
    val ext = PaperPulseTheme.extended
    var showCitationSheet by remember { mutableStateOf(false) }

    Card(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onOpen),
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, ext.border)
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Top
            ) {
                FlowRow(
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    FieldAffinityTag(fieldLabel = paper.displayFieldTag)
                    paper.displaySecondaryFieldTag?.let { secondary ->
                        SecondaryFieldAffinityTag(fieldLabel = secondary)
                    }
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    FormatBadge(paper.format)
                    IconButton(
                        onClick = { showCitationSheet = true },
                        modifier = Modifier.size(30.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.FormatQuote,
                            contentDescription = "Citar paper",
                            tint = ext.textMuted,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    IconButton(
                        onClick = onToggleSave,
                        modifier = Modifier.size(30.dp)
                    ) {
                        Icon(
                            imageVector = if (libraryItem != null) Icons.Filled.Bookmark else Icons.Outlined.BookmarkBorder,
                            contentDescription = "Guardar para leer offline",
                            tint = if (libraryItem != null) MaterialTheme.colorScheme.primary else ext.textMuted
                        )
                    }
                }
            }

            Text(
                text = paper.title,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis
            )

            if (paper.authors.isNotEmpty()) {
                Text(
                    text = paper.authors.joinToString(", "),
                    color = ext.textMuted,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            HorizontalDivider(color = ext.border)

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "${paper.year} · ${paper.citations} citas",
                    color = ext.textMuted,
                    fontSize = 12.sp
                )
                if (libraryItem != null) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (libraryItem.offlineState != OfflineState.NONE) {
                            OfflineStatusPill(libraryItem.offlineState, libraryItem.downloadProgressPct)
                        }
                        StatusPill(libraryItem.status)
                    }
                } else {
                    Text(
                        text = paper.source,
                        color = ext.textMuted,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }

    if (showCitationSheet) {
        CitationSheet(
            papers = listOf(paper),
            headerTitle = paper.title,
            onDismiss = { showCitationSheet = false }
        )
    }
}

@Composable
fun TopicFilterChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(999.dp),
        color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, if (selected) MaterialTheme.colorScheme.primary else ext.border)
    ) {
        Text(
            text = label,
            color = if (selected) MaterialTheme.colorScheme.onPrimary else ext.textMuted,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
        )
    }
}
