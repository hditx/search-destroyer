package com.paperpulse.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperCollection
import com.paperpulse.ui.theme.PaperPulseTheme

val CollectionColorPresets = listOf(
    "#8B5CF6", // Amatista
    "#A855F7", // Lavanda intenso
    "#C026D3", // Ciruela
    "#6D28D9", // Violeta profundo
    "#DB2777"  // Magenta académico
)

fun parseCollectionColor(hex: String?, fallback: Color): Color {
    if (hex.isNullOrBlank()) return fallback
    return runCatching { Color(android.graphics.Color.parseColor(hex)) }.getOrDefault(fallback)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddToCollectionSheet(
    paper: Paper,
    collections: List<PaperCollection>,
    onToggleMembership: (collectionId: String, included: Boolean) -> Unit,
    onCreateCollection: (name: String, description: String?, colorHex: String) -> Unit,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    var showCreateInline by remember { mutableStateOf(false) }
    var newName by remember { mutableStateOf("") }
    var newColor by remember { mutableStateOf(CollectionColorPresets.first()) }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = "Guardar en carpetas",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Text(
                text = paper.title,
                color = ext.textMuted,
                fontSize = 12.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )

            HorizontalDivider(color = ext.border)

            if (collections.isEmpty()) {
                Text(
                    text = "Aún no tienes carpetas creadas. Crea una para organizar tus papers por proyecto o tema.",
                    color = ext.textMuted,
                    fontSize = 12.sp
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    collections.forEach { col ->
                        val isMember = paper.id in col.paperIds
                        val dotColor = parseCollectionColor(col.colorHex, MaterialTheme.colorScheme.primary)
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.surface,
                            border = BorderStroke(1.dp, if (isMember) MaterialTheme.colorScheme.primary.copy(alpha = 0.45f) else ext.border),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onToggleMembership(col.id, !isMember) }
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    modifier = Modifier.weight(1f)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(10.dp)
                                            .clip(CircleShape)
                                            .background(dotColor)
                                    )
                                    Column {
                                        Text(
                                            text = col.name,
                                            fontWeight = FontWeight.Medium,
                                            fontSize = 13.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        Text(
                                            text = "${col.paperCount} papers",
                                            color = ext.textMuted,
                                            fontSize = 11.sp
                                        )
                                    }
                                }
                                Checkbox(
                                    checked = isMember,
                                    onCheckedChange = { checked -> onToggleMembership(col.id, checked) }
                                )
                            }
                        }
                    }
                }
            }

            if (showCreateInline) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = newName,
                        onValueChange = { newName = it.take(80) },
                        label = { Text("Nombre de la nueva carpeta") },
                        placeholder = { Text("Ej. Tesis Paralelismo") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    ColorPresetRow(selectedHex = newColor, onSelect = { newColor = it })
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)
                    ) {
                        TextButton(onClick = { showCreateInline = false }) {
                            Text("Cancelar")
                        }
                        Button(
                            enabled = newName.trim().isNotEmpty(),
                            onClick = {
                                onCreateCollection(newName.trim(), null, newColor)
                                newName = ""
                                showCreateInline = false
                            }
                        ) {
                            Text("Crear carpeta")
                        }
                    }
                }
            } else {
                OutlinedButton(
                    onClick = { showCreateInline = true },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Icon(Icons.Outlined.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                    Text(" Nueva carpeta", fontSize = 13.sp)
                }
            }
        }
    }
}

@Composable
fun CreateCollectionDialog(
    onCreate: (name: String, description: String?, colorHex: String) -> Unit,
    onDismiss: () -> Unit
) {
    var name by remember { mutableStateOf("") }
    var description by remember { mutableStateOf("") }
    var selectedColor by remember { mutableStateOf(CollectionColorPresets.first()) }

    AlertDialog(
        onDismissRequest = onDismiss,
        icon = { Icon(Icons.Outlined.Folder, contentDescription = null) },
        title = { Text("Nueva colección", fontWeight = FontWeight.Bold) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it.take(80) },
                    label = { Text("Nombre") },
                    placeholder = { Text("Ej. Psicología del consumidor") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = description,
                    onValueChange = { description = it.take(240) },
                    label = { Text("Descripción (opcional)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                ColorPresetRow(selectedHex = selectedColor, onSelect = { selectedColor = it })
            }
        },
        confirmButton = {
            Button(
                enabled = name.trim().isNotEmpty(),
                onClick = {
                    onCreate(
                        name.trim(),
                        description.trim().takeIf { it.isNotEmpty() },
                        selectedColor
                    )
                    onDismiss()
                }
            ) {
                Text("Crear")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancelar")
            }
        }
    )
}

@Composable
private fun ColorPresetRow(selectedHex: String, onSelect: (String) -> Unit) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        CollectionColorPresets.forEach { hex ->
            val color = parseCollectionColor(hex, MaterialTheme.colorScheme.primary)
            val isSelected = hex.equals(selectedHex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(26.dp)
                    .clip(CircleShape)
                    .background(color)
                    .then(
                        if (isSelected) {
                            Modifier.border(2.5.dp, MaterialTheme.colorScheme.onSurface, CircleShape)
                        } else {
                            Modifier
                        }
                    )
                    .clickable { onSelect(hex) }
            )
        }
    }
}
