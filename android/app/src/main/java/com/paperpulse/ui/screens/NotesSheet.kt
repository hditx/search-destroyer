package com.paperpulse.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BookmarkAdd
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.PaperNote
import com.paperpulse.ui.components.TopicFilterChip
import com.paperpulse.ui.theme.PaperPulseTheme

private val HighlightColorPresets = listOf(
    "#A855F7", // Amatista
    "#F59E0B", // Ámbar
    "#10B981", // Esmeralda
    "#EC4899"  // Rosa
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NotesSheet(
    paperTitle: String,
    currentPage: Int?,
    sectionHeadings: List<String> = emptyList(),
    notes: List<PaperNote>,
    onCreateNote: (
        kind: NoteKind,
        pageNumber: Int?,
        sectionHeading: String?,
        quoteText: String?,
        body: String?,
        colorHex: String?
    ) -> Unit,
    onDeleteNote: (noteId: String) -> Unit,
    onJumpToPage: ((Int) -> Unit)? = null,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended

    var createKind by remember { mutableStateOf(NoteKind.NOTE) }
    var filterKind by remember { mutableStateOf<NoteKind?>(null) }
    var bodyInput by remember { mutableStateOf("") }
    var quoteInput by remember { mutableStateOf("") }
    var selectedSection by remember(sectionHeadings) { mutableStateOf(sectionHeadings.firstOrNull()) }
    var selectedColor by remember { mutableStateOf(HighlightColorPresets.first()) }

    val filteredNotes = remember(notes, filterKind) {
        if (filterKind == null) notes else notes.filter { it.kind == filterKind }
    }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Notas y Marcadores (${notes.size})",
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
                }

                if (currentPage != null) {
                    OutlinedButton(
                        onClick = {
                            onCreateNote(
                                NoteKind.BOOKMARK,
                                currentPage,
                                null,
                                null,
                                "Marcador en página $currentPage",
                                "#A855F7"
                            )
                        },
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.BookmarkAdd,
                            contentDescription = null,
                            modifier = Modifier.size(15.dp)
                        )
                        Text(" Pág. $currentPage", fontSize = 12.sp)
                    }
                }
            }

            // Composer kind selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                NoteKind.entries.forEach { kind ->
                    TopicFilterChip(
                        label = kind.displayName,
                        selected = createKind == kind,
                        onClick = { createKind = kind }
                    )
                }
            }

            // Section selector in Reader Mode when headings exist
            if (currentPage == null && sectionHeadings.isNotEmpty()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    sectionHeadings.take(8).forEach { heading ->
                        TopicFilterChip(
                            label = heading.take(28),
                            selected = selectedSection == heading,
                            onClick = { selectedSection = heading }
                        )
                    }
                }
            }

            if (createKind == NoteKind.HIGHLIGHT) {
                OutlinedTextField(
                    value = quoteInput,
                    onValueChange = { quoteInput = it.take(1200) },
                    label = { Text("Fragmento subrayado") },
                    placeholder = { Text("Pega o escribe la cita clave...") },
                    minLines = 2,
                    maxLines = 3,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Color:", color = ext.textMuted, fontSize = 12.sp)
                    HighlightColorPresets.forEach { hex ->
                        val color = parseCollectionColor(hex, MaterialTheme.colorScheme.primary)
                        val isSelected = hex == selectedColor
                        Box(
                            modifier = Modifier
                                .size(22.dp)
                                .clip(CircleShape)
                                .background(color)
                                .then(
                                    if (isSelected) {
                                        Modifier.border(2.dp, MaterialTheme.colorScheme.onSurface, CircleShape)
                                    } else {
                                        Modifier
                                    }
                                )
                                .clickable { selectedColor = hex }
                        )
                    }
                }
            }

            OutlinedTextField(
                value = bodyInput,
                onValueChange = { bodyInput = it.take(4000) },
                label = {
                    Text(
                        when (createKind) {
                            NoteKind.NOTE -> if (currentPage != null) "Nota (Pág. $currentPage)" else "Nota"
                            NoteKind.HIGHLIGHT -> "Comentario (opcional)"
                            NoteKind.BOOKMARK -> "Etiqueta del marcador (opcional)"
                        }
                    )
                },
                placeholder = { Text("Escribe tu idea o apunte offline...") },
                minLines = 1,
                maxLines = 3,
                modifier = Modifier.fillMaxWidth()
            )

            val canSave = when (createKind) {
                NoteKind.NOTE -> bodyInput.trim().isNotEmpty()
                NoteKind.HIGHLIGHT -> quoteInput.trim().isNotEmpty() || bodyInput.trim().isNotEmpty()
                NoteKind.BOOKMARK -> currentPage != null || selectedSection != null || bodyInput.trim().isNotEmpty()
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End
            ) {
                Button(
                    enabled = canSave,
                    onClick = {
                        onCreateNote(
                            createKind,
                            currentPage,
                            if (currentPage == null) selectedSection else null,
                            if (createKind == NoteKind.HIGHLIGHT) quoteInput.trim().takeIf { it.isNotEmpty() } else null,
                            bodyInput.trim().takeIf { it.isNotEmpty() },
                            if (createKind == NoteKind.HIGHLIGHT) selectedColor else null
                        )
                        bodyInput = ""
                        quoteInput = ""
                    }
                ) {
                    Text("Guardar ${createKind.displayName.lowercase()}", fontSize = 12.sp)
                }
            }

            HorizontalDivider(color = ext.border)

            // Filter bar for existing notes
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                TopicFilterChip(
                    label = "Todas (${notes.size})",
                    selected = filterKind == null,
                    onClick = { filterKind = null }
                )
                NoteKind.entries.forEach { k ->
                    val count = notes.count { it.kind == k }
                    TopicFilterChip(
                        label = "${k.displayName} ($count)",
                        selected = filterKind == k,
                        onClick = { filterKind = k }
                    )
                }
            }

            if (filteredNotes.isEmpty()) {
                Text(
                    text = "Aún no tienes apuntes guardados para este paper.",
                    color = ext.textMuted,
                    fontSize = 12.sp,
                    modifier = Modifier.padding(vertical = 8.dp)
                )
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 240.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(filteredNotes, key = { it.id }) { item ->
                        val accent = parseCollectionColor(item.colorHex, MaterialTheme.colorScheme.primary)
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.surface,
                            border = BorderStroke(1.dp, ext.border),
                            modifier = Modifier
                                .fillMaxWidth()
                                .then(
                                    if (item.pageNumber != null && onJumpToPage != null) {
                                        Modifier.clickable {
                                            onJumpToPage(item.pageNumber)
                                            onDismiss()
                                        }
                                    } else {
                                        Modifier
                                    }
                                )
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.Top
                            ) {
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(8.dp)
                                                .clip(CircleShape)
                                                .background(accent)
                                        )
                                        Text(
                                            text = buildString {
                                                append(item.kind.displayName)
                                                item.pageNumber?.let { append(" · Pág. $it") }
                                                item.sectionHeading?.let { append(" · $it") }
                                            },
                                            color = MaterialTheme.colorScheme.primary,
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    item.quoteText?.let { quote ->
                                        Text(
                                            text = "“$quote”",
                                            fontStyle = FontStyle.Italic,
                                            color = MaterialTheme.colorScheme.onSurface,
                                            fontSize = 12.sp
                                        )
                                    }
                                    item.body?.let { body ->
                                        Text(
                                            text = body,
                                            color = if (item.quoteText != null) ext.textMuted else MaterialTheme.colorScheme.onSurface,
                                            fontSize = 12.sp
                                        )
                                    }
                                }
                                IconButton(
                                    onClick = { onDeleteNote(item.id) },
                                    modifier = Modifier.size(30.dp)
                                ) {
                                    Icon(
                                        imageVector = Icons.Outlined.DeleteOutline,
                                        contentDescription = "Eliminar nota",
                                        tint = ext.textMuted,
                                        modifier = Modifier.size(16.dp)
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
