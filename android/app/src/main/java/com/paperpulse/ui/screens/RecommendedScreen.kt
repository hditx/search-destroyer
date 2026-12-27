package com.paperpulse.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ThumbDownOffAlt
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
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
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.RecommendationItem
import com.paperpulse.ui.RecommendationsUiState
import com.paperpulse.ui.components.PaperCard
import com.paperpulse.ui.components.TopicFilterChip
import com.paperpulse.ui.theme.PaperPulseTheme

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RecommendedScreen(
    state: RecommendationsUiState,
    availableInterests: List<String>,
    libraryMap: Map<String, LibraryItem>,
    onOpenPaper: (Paper) -> Unit,
    onToggleSave: (Paper) -> Unit,
    onDismissRecommendation: (RecommendationItem) -> Unit,
    onSaveInterests: (List<String>) -> Unit
) {
    val ext = PaperPulseTheme.extended
    var showInterestsDialog by remember { mutableStateOf(false) }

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
                        text = "Recomendados para ti",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        text = "Adaptado a tus lecturas, cruces temáticos y preferencias.",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                }
                TextButton(
                    onClick = { showInterestsDialog = true },
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Tune,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = " Intereses",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }

        if (state.bundle.topicProfile.isNotEmpty()) {
            item {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "Tu perfil de tópicos activos",
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 13.sp
                            )
                            TextButton(
                                onClick = { showInterestsDialog = true },
                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                            ) {
                                Text("Editar", fontSize = 12.sp)
                            }
                        }
                        state.bundle.topicProfile.take(5).forEach { affinity ->
                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text(text = affinity.topic, fontSize = 12.sp)
                                    Text(
                                        text = "${affinity.percentage}%",
                                        color = ext.textMuted,
                                        fontSize = 12.sp,
                                        fontFamily = FontFamily.Monospace
                                    )
                                }
                                LinearProgressIndicator(
                                    progress = { (affinity.percentage / 100f).coerceIn(0f, 1f) },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(6.dp)
                                        .clip(RoundedCornerShape(999.dp)),
                                    color = MaterialTheme.colorScheme.primary,
                                    trackColor = MaterialTheme.colorScheme.background
                                )
                            }
                        }
                    }
                }
            }
        }

        if (state.isLoading) {
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 28.dp),
                    contentAlignment = Alignment.Center
                ) {
                    CircularProgressIndicator()
                }
            }
        } else {
            items(state.bundle.items, key = { it.paper.id }) { rec ->
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = rec.reasonSummary ?: "Porque viste ${rec.reasonTopic}",
                            color = ext.textMuted,
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 8.dp)
                        )
                        Text(
                            text = "${rec.matchScore}% afinidad",
                            color = MaterialTheme.colorScheme.primary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                    PaperCard(
                        paper = rec.paper,
                        libraryItem = libraryMap[rec.paper.id],
                        onOpen = { onOpenPaper(rec.paper) },
                        onToggleSave = { onToggleSave(rec.paper) }
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End
                    ) {
                        TextButton(
                            onClick = { onDismissRecommendation(rec) },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.ThumbDownOffAlt,
                                contentDescription = null,
                                tint = ext.textMuted,
                                modifier = Modifier.size(14.dp)
                            )
                            Text(
                                text = " Mostrar menos de este tema",
                                color = ext.textMuted,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
            }
        }
    }

    if (showInterestsDialog) {
        val currentTopicsLower = state.bundle.topicProfile.map { it.topic.lowercase() }.toSet()
        var selected by remember(showInterestsDialog) {
            val preselected = availableInterests.filter { it.lowercase() in currentTopicsLower }.toSet()
            mutableStateOf(
                preselected.ifEmpty {
                    setOf("Arquitecturas Paralelas", "Psicología", "Marketing")
                }
            )
        }

        AlertDialog(
            onDismissRequest = { showInterestsDialog = false },
            title = {
                Text(
                    text = "Editar intereses",
                    fontWeight = FontWeight.Bold
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        text = "Elige entre 1 y 8 áreas para personalizar tus recomendaciones en Para ti:",
                        color = ext.textMuted,
                        fontSize = 12.sp
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        availableInterests.forEach { topic ->
                            val isSelected = topic in selected
                            TopicFilterChip(
                                label = topic,
                                selected = isSelected,
                                onClick = {
                                    selected = if (isSelected) {
                                        if (selected.size > 1) selected - topic else selected
                                    } else if (selected.size < 8) {
                                        selected + topic
                                    } else {
                                        selected
                                    }
                                }
                            )
                        }
                    }
                }
            },
            confirmButton = {
                Button(
                    enabled = selected.isNotEmpty(),
                    onClick = {
                        onSaveInterests(selected.toList())
                        showInterestsDialog = false
                    }
                ) {
                    Text("Guardar")
                }
            },
            dismissButton = {
                TextButton(onClick = { showInterestsDialog = false }) {
                    Text("Cancelar")
                }
            }
        )
    }
}
