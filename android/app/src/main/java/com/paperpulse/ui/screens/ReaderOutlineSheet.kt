package com.paperpulse.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.PaperNote
import com.paperpulse.domain.model.PdfOutlineItem
import com.paperpulse.ui.theme.PaperPulseTheme

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PdfOutlineSheet(
    paperTitle: String,
    totalPages: Int,
    currentPage: Int,
    outline: List<PdfOutlineItem>,
    bookmarks: List<PaperNote>,
    isIndexing: Boolean,
    onJumpToPage: (Int) -> Unit,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    var pageInput by remember { mutableStateOf(currentPage.toString()) }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = "Índice del PDF",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Text(
                text = "$paperTitle · $totalPages páginas",
                color = ext.textMuted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )

            // Direct page jump
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = pageInput,
                    onValueChange = { pageInput = it.filter { ch -> ch.isDigit() }.take(5) },
                    label = { Text("Ir a página (1–$totalPages)") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f)
                )
                Button(
                    enabled = (pageInput.toIntOrNull() ?: 0) in 1..totalPages,
                    onClick = {
                        pageInput.toIntOrNull()?.let { target ->
                            onJumpToPage(target.coerceIn(1, totalPages))
                            onDismiss()
                        }
                    }
                ) {
                    Text("Ir")
                }
            }

            HorizontalDivider(color = ext.border)

            if (bookmarks.isNotEmpty()) {
                Text(
                    text = "Tus marcadores (${bookmarks.size})",
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.primary
                )
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    bookmarks.take(6).forEach { bm ->
                        val page = bm.pageNumber ?: return@forEach
                        OutlineRow(
                            title = bm.body?.takeIf { it.isNotBlank() } ?: "Marcador",
                            badge = "Pág. $page",
                            highlighted = page == currentPage,
                            onClick = {
                                onJumpToPage(page)
                                onDismiss()
                            }
                        )
                    }
                }
            }

            Text(
                text = "Secciones detectadas",
                fontWeight = FontWeight.SemiBold,
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.primary
            )

            when {
                isIndexing && outline.isEmpty() -> {
                    Text(
                        text = "Indexando estructura del PDF...",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                outline.isEmpty() -> {
                    Text(
                        text = "No se detectaron encabezados estructurados en este PDF. Usa el salto rápido de página arriba.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 260.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        items(outline) { entry ->
                            OutlineRow(
                                title = entry.title,
                                badge = "Pág. ${entry.pageNumber}",
                                highlighted = entry.pageNumber == currentPage,
                                onClick = {
                                    onJumpToPage(entry.pageNumber)
                                    onDismiss()
                                }
                            )
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ArticleOutlineSheet(
    paperTitle: String,
    sections: List<ArticleSection>,
    onSelectSection: (Int) -> Unit,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                text = "Tabla de Contenidos (${sections.size})",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Text(
                text = paperTitle,
                color = ext.textMuted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            HorizontalDivider(color = ext.border)

            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 320.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                itemsIndexed(sections) { idx, section ->
                    OutlineRow(
                        title = section.heading,
                        badge = "#${idx + 1}",
                        highlighted = false,
                        onClick = {
                            onSelectSection(idx)
                            onDismiss()
                        }
                    )
                }
            }
        }
    }
}

@Composable
private fun OutlineRow(
    title: String,
    badge: String,
    highlighted: Boolean,
    onClick: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    Surface(
        shape = RoundedCornerShape(10.dp),
        color = if (highlighted) ext.surfaceSoft else MaterialTheme.colorScheme.surface,
        border = BorderStroke(
            1.dp,
            if (highlighted) MaterialTheme.colorScheme.primary.copy(alpha = 0.5f) else ext.border
        ),
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = title,
                fontSize = 13.sp,
                fontWeight = if (highlighted) FontWeight.SemiBold else FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(end = 8.dp)
            )
            Text(
                text = badge,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                color = MaterialTheme.colorScheme.primary,
                fontWeight = FontWeight.SemiBold
            )
        }
    }
}
