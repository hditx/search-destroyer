package com.paperpulse.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CreateNewFolder
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.FormatQuote
import androidx.compose.material.icons.outlined.IosShare
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.OfflineState
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperCollection
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.ui.components.FieldAffinityTag
import com.paperpulse.ui.components.FormatBadge
import com.paperpulse.ui.components.OfflineStatusPill
import com.paperpulse.ui.components.StatusPill
import com.paperpulse.ui.theme.PaperPulseTheme

@Composable
fun LibraryScreen(
    items: List<LibraryItem>,
    collections: List<PaperCollection>,
    onOpenPaper: (Paper) -> Unit,
    onChangeStatus: (Paper, ReadingStatus) -> Unit,
    onDownloadOffline: (Paper) -> Unit,
    onRemove: (String) -> Unit,
    onCreateCollection: (name: String, description: String?, colorHex: String) -> Unit,
    onDeleteCollection: (String) -> Unit,
    onTogglePaperInCollection: (collectionId: String, paperId: String, included: Boolean) -> Unit
) {
    val ext = PaperPulseTheme.extended
    var selectedTab by remember { mutableStateOf(ReadingStatus.TO_READ) }
    var selectedCollectionId by remember { mutableStateOf<String?>(null) }
    var showCreateDialog by remember { mutableStateOf(false) }
    var paperForCollections by remember { mutableStateOf<Paper?>(null) }
    var collectionPendingDelete by remember { mutableStateOf<PaperCollection?>(null) }
    var citationTarget by remember { mutableStateOf<Pair<String, List<Paper>>?>(null) }

    val activeCollection = collections.firstOrNull { it.id == selectedCollectionId }

    val toReadCount = items.count { it.status == ReadingStatus.TO_READ }
    val readingCount = items.count { it.status == ReadingStatus.READING }
    val readCount = items.count { it.status == ReadingStatus.READ }

    val filtered = if (activeCollection != null) {
        items.filter { it.paper.id in activeCollection.paperIds }
    } else {
        items.filter { it.status == selectedTab }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp)
                ) {
                    Text(
                        text = "Mi Biblioteca Offline",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        text = "Organiza tus papers offline por estado de lectura o carpetas.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                IconButton(onClick = { showCreateDialog = true }) {
                    Icon(
                        imageVector = Icons.Outlined.CreateNewFolder,
                        contentDescription = "Nueva carpeta",
                        tint = MaterialTheme.colorScheme.primary
                    )
                }
            }
        }

        item {
            LazyRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                item(key = "all_collections") {
                    val selected = activeCollection == null
                    Surface(
                        onClick = { selectedCollectionId = null },
                        shape = RoundedCornerShape(999.dp),
                        color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
                        border = BorderStroke(1.dp, if (selected) MaterialTheme.colorScheme.primary else ext.border)
                    ) {
                        Text(
                            text = "Todas (${items.size})",
                            color = if (selected) MaterialTheme.colorScheme.onPrimary else ext.textMuted,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
                        )
                    }
                }

                items(collections, key = { it.id }) { col ->
                    val selected = col.id == selectedCollectionId
                    val dotColor = parseCollectionColor(col.colorHex, MaterialTheme.colorScheme.primary)
                    Surface(
                        onClick = {
                            selectedCollectionId = if (selected) null else col.id
                        },
                        shape = RoundedCornerShape(999.dp),
                        color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
                        border = BorderStroke(1.dp, if (selected) MaterialTheme.colorScheme.primary else ext.border)
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(if (selected) MaterialTheme.colorScheme.onPrimary else dotColor)
                            )
                            Text(
                                text = "${col.name} (${col.paperCount})",
                                color = if (selected) MaterialTheme.colorScheme.onPrimary else ext.textMuted,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }

                item(key = "new_collection") {
                    Surface(
                        onClick = { showCreateDialog = true },
                        shape = RoundedCornerShape(999.dp),
                        color = ext.surfaceSoft,
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.4f))
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.Add,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(14.dp)
                            )
                            Text(
                                text = "Nueva",
                                color = MaterialTheme.colorScheme.primary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }
                }
            }
        }

        if (activeCollection != null) {
            item {
                Card(
                    shape = RoundedCornerShape(14.dp),
                    colors = CardDefaults.cardColors(containerColor = ext.surfaceSoft),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Carpeta: ${activeCollection.name}",
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 13.sp,
                                color = MaterialTheme.colorScheme.primary
                            )
                            Text(
                                text = activeCollection.description
                                    ?: "${activeCollection.paperCount} papers asignados",
                                color = ext.textMuted,
                                fontSize = 12.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (filtered.isNotEmpty()) {
                                IconButton(
                                    onClick = {
                                        citationTarget = activeCollection.name to filtered.map { it.paper }
                                    }
                                ) {
                                    Icon(
                                        imageVector = Icons.Outlined.IosShare,
                                        contentDescription = "Exportar citas de la carpeta",
                                        tint = MaterialTheme.colorScheme.primary
                                    )
                                }
                            }
                            IconButton(onClick = { collectionPendingDelete = activeCollection }) {
                                Icon(
                                    imageVector = Icons.Outlined.DeleteOutline,
                                    contentDescription = "Eliminar carpeta",
                                    tint = ext.textMuted
                                )
                            }
                        }
                    }
                }
            }
        } else {
            item {
                val tabs = listOf(
                    ReadingStatus.TO_READ to "Por leer ($toReadCount)",
                    ReadingStatus.READING to "Leyendo ($readingCount)",
                    ReadingStatus.READ to "Leídos ($readCount)"
                )
                SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                    tabs.forEachIndexed { idx, (status, label) ->
                        SegmentedButton(
                            selected = selectedTab == status,
                            onClick = { selectedTab = status },
                            shape = SegmentedButtonDefaults.itemShape(index = idx, count = tabs.size)
                        ) {
                            Text(label, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }

        if (filtered.isEmpty()) {
            item {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            text = if (activeCollection != null) {
                                "Esta carpeta aún no tiene papers"
                            } else {
                                "Sin papers en esta lista"
                            },
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            text = if (activeCollection != null) {
                                "Toca el botón de carpeta en cualquier paper de tu biblioteca para asignarlo aquí."
                            } else {
                                "Guarda papers desde Inicio, Buscador o Recomendados para leerlos incluso sin conexión."
                            },
                            color = ext.textMuted,
                            fontSize = 12.sp
                        )
                    }
                }
            }
        } else {
            items(filtered, key = { it.paper.id }) { item ->
                val assignedCount = collections.count { item.paper.id in it.paperIds }
                Card(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onOpenPaper(item.paper) },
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
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            FieldAffinityTag(
                                fieldLabel = item.paper.displayFieldTag,
                                modifier = Modifier.weight(1f, fill = false)
                            )
                            Row(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (activeCollection != null) {
                                    StatusPill(item.status)
                                }
                                OfflineStatusPill(item.offlineState, item.downloadProgressPct)
                                FormatBadge(item.paper.format)
                            }
                        }

                        Text(
                            text = item.paper.title,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 3,
                            overflow = TextOverflow.Ellipsis
                        )

                        if (item.status == ReadingStatus.READING) {
                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text(
                                        text = if (item.currentPage != null && item.totalPages != null) {
                                            "Página ${item.currentPage} de ${item.totalPages}"
                                        } else {
                                            "Progreso de lectura"
                                        },
                                        color = ext.textMuted,
                                        fontSize = 12.sp
                                    )
                                    Text(
                                        text = "${item.progressPct}%",
                                        fontFamily = FontFamily.Monospace,
                                        fontSize = 12.sp,
                                        color = ext.warning
                                    )
                                }
                                LinearProgressIndicator(
                                    progress = { (item.progressPct / 100f).coerceIn(0f, 1f) },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(6.dp)
                                        .clip(RoundedCornerShape(999.dp)),
                                    color = ext.warning,
                                    trackColor = MaterialTheme.colorScheme.background
                                )
                            }
                        }

                        HorizontalDivider(color = ext.border)

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            if (item.status != ReadingStatus.READ) {
                                Button(
                                    onClick = { onChangeStatus(item.paper, ReadingStatus.READ) },
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                                ) {
                                    Text("Marcar leído", fontSize = 12.sp)
                                }
                            } else {
                                OutlinedButton(
                                    onClick = { onChangeStatus(item.paper, ReadingStatus.TO_READ) },
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                                ) {
                                    Text("Releer", fontSize = 12.sp)
                                }
                            }

                            OutlinedButton(
                                onClick = { paperForCollections = item.paper },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Folder,
                                    contentDescription = null,
                                    modifier = Modifier.size(14.dp)
                                )
                                Text(
                                    text = if (assignedCount > 0) " ($assignedCount)" else " Carpeta",
                                    fontSize = 12.sp
                                )
                            }

                            IconButton(
                                onClick = { citationTarget = item.paper.title to listOf(item.paper) },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.FormatQuote,
                                    contentDescription = "Citar paper",
                                    tint = ext.textMuted,
                                    modifier = Modifier.size(18.dp)
                                )
                            }

                            if (!item.offlineState.isAvailableOffline && item.offlineState != OfflineState.DOWNLOADING) {
                                OutlinedButton(
                                    onClick = { onDownloadOffline(item.paper) },
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                                ) {
                                    Text("Descargar", fontSize = 12.sp)
                                }
                            }

                            OutlinedButton(
                                onClick = { onRemove(item.paper.id) },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                            ) {
                                Text("Quitar", fontSize = 12.sp)
                            }
                        }
                    }
                }
            }
        }
    }

    if (showCreateDialog) {
        CreateCollectionDialog(
            onCreate = onCreateCollection,
            onDismiss = { showCreateDialog = false }
        )
    }

    paperForCollections?.let { targetPaper ->
        AddToCollectionSheet(
            paper = targetPaper,
            collections = collections,
            onToggleMembership = { colId, included ->
                onTogglePaperInCollection(colId, targetPaper.id, included)
            },
            onCreateCollection = { name, desc, color ->
                onCreateCollection(name, desc, color)
            },
            onDismiss = { paperForCollections = null }
        )
    }

    collectionPendingDelete?.let { col ->
        AlertDialog(
            onDismissRequest = { collectionPendingDelete = null },
            title = { Text("Eliminar carpeta") },
            text = {
                Text(
                    "Se eliminará la carpeta \"${col.name}\". Tus papers seguirán guardados en Mi Biblioteca.",
                    fontSize = 13.sp
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        onDeleteCollection(col.id)
                        if (selectedCollectionId == col.id) selectedCollectionId = null
                        collectionPendingDelete = null
                    }
                ) {
                    Text("Eliminar")
                }
            },
            dismissButton = {
                TextButton(onClick = { collectionPendingDelete = null }) {
                    Text("Cancelar")
                }
            }
        )
    }

    citationTarget?.let { (header, papersToCite) ->
        CitationSheet(
            papers = papersToCite,
            headerTitle = header,
            onDismiss = { citationTarget = null }
        )
    }
}
