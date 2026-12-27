package com.paperpulse.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Clear
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.LibraryItem
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.ui.SearchUiState
import com.paperpulse.ui.components.PaperCard
import com.paperpulse.ui.components.TopicFilterChip
import com.paperpulse.ui.theme.PaperPulseTheme

@Composable
fun SearchScreen(
    state: SearchUiState,
    topics: List<String>,
    libraryMap: Map<String, LibraryItem>,
    onQueryChange: (String) -> Unit,
    onToggleAdvanced: () -> Unit,
    onTopicChange: (String) -> Unit,
    onAuthorChange: (String) -> Unit,
    onYearFromChange: (String) -> Unit,
    onFormatChange: (PaperFormat?) -> Unit,
    onClearAdvanced: () -> Unit,
    onSearch: () -> Unit,
    onLoadMore: () -> Unit,
    onOpenPaper: (Paper) -> Unit,
    onToggleSave: (Paper) -> Unit
) {
    val ext = PaperPulseTheme.extended

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Text(
                text = "Buscador",
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold
            )
        }

        // Simple Search Bar (just a word or title!)
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = state.query,
                    onValueChange = onQueryChange,
                    placeholder = { Text("Escribe una palabra o título...", fontSize = 13.sp) },
                    leadingIcon = { Icon(Icons.Outlined.Search, contentDescription = null) },
                    trailingIcon = {
                        if (state.query.isNotEmpty()) {
                            IconButton(onClick = { onQueryChange("") }) {
                                Icon(Icons.Outlined.Clear, contentDescription = "Limpiar")
                            }
                        }
                    },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { onSearch() }),
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = onSearch,
                    enabled = state.query.isNotBlank(),
                    shape = RoundedCornerShape(14.dp)
                ) {
                    Text("Buscar", fontSize = 13.sp)
                }
            }
        }

        // Toggle for Advanced Search Mode (collapsed by default!)
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                TextButton(
                    onClick = onToggleAdvanced,
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp)
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Tune,
                        contentDescription = null,
                        modifier = Modifier
                            .size(16.dp)
                            .padding(end = 4.dp)
                    )
                    val suffix = if (state.activeAdvancedFilterCount > 0) {
                        " (${state.activeAdvancedFilterCount})"
                    } else {
                        ""
                    }
                    Text(
                        text = if (state.isAdvancedOpen) {
                            "Ocultar búsqueda avanzada$suffix ▲"
                        } else {
                            "Búsqueda avanzada$suffix ▾"
                        },
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }

                if (state.activeAdvancedFilterCount > 0) {
                    TextButton(
                        onClick = onClearAdvanced,
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp)
                    ) {
                        Text("Limpiar filtros", fontSize = 12.sp, color = ext.textMuted)
                    }
                }
            }
        }

        // Collapsible Advanced Search Panel
        item {
            AnimatedVisibility(visible = state.isAdvancedOpen) {
                Card(
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Text(
                            text = "Filtros avanzados (opcionales)",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold
                        )

                        // Discipline
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Disciplina", fontSize = 12.sp, color = ext.textMuted)
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(topics) { topic ->
                                    TopicFilterChip(
                                        label = topic,
                                        selected = state.selectedTopic == topic,
                                        onClick = { onTopicChange(topic) }
                                    )
                                }
                            }
                        }

                        // Format
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text("Formato", fontSize = 12.sp, color = ext.textMuted)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                TopicFilterChip(
                                    label = "Todos",
                                    selected = state.formatFilter == null,
                                    onClick = { onFormatChange(null) }
                                )
                                TopicFilterChip(
                                    label = "Solo PDF",
                                    selected = state.formatFilter == PaperFormat.PDF,
                                    onClick = { onFormatChange(PaperFormat.PDF) }
                                )
                                TopicFilterChip(
                                    label = "HTML",
                                    selected = state.formatFilter == PaperFormat.HTML,
                                    onClick = { onFormatChange(PaperFormat.HTML) }
                                )
                            }
                        }

                        // Author & Year From
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            OutlinedTextField(
                                value = state.authorFilter,
                                onValueChange = onAuthorChange,
                                label = { Text("Autor", fontSize = 12.sp) },
                                singleLine = true,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.weight(1.4f)
                            )
                            OutlinedTextField(
                                value = state.yearFromFilter,
                                onValueChange = onYearFromChange,
                                label = { Text("Desde año", fontSize = 12.sp) },
                                placeholder = { Text("2022", fontSize = 12.sp) },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.weight(1f)
                            )
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.End,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            OutlinedButton(
                                onClick = onClearAdvanced,
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                                modifier = Modifier.padding(end = 8.dp)
                            ) {
                                Text("Limpiar", fontSize = 12.sp)
                            }
                            Button(
                                onClick = onSearch,
                                enabled = state.query.isNotBlank(),
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp)
                            ) {
                                Text("Aplicar y buscar", fontSize = 12.sp)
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
        } else if (state.error != null) {
            item {
                Text(text = state.error, color = MaterialTheme.colorScheme.error, fontSize = 13.sp)
            }
        } else if (state.results.isEmpty()) {
            item {
                Text(
                    text = if (state.hasSearched) {
                        "No se encontraron papers para \"${state.query}\". Prueba otra palabra o ajusta los filtros."
                    } else {
                        "Escribe una palabra o el título de un paper y toca Buscar. Si necesitas filtrar por autor, año o formato, abre Búsqueda avanzada."
                    },
                    color = ext.textMuted,
                    fontSize = 13.sp
                )
            }
        } else {
            items(state.results, key = { it.id }) { paper ->
                PaperCard(
                    paper = paper,
                    libraryItem = libraryMap[paper.id],
                    onOpen = { onOpenPaper(paper) },
                    onToggleSave = { onToggleSave(paper) }
                )
            }

            if (state.nextCursor != null) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        if (state.isLoadingMore) {
                            CircularProgressIndicator(modifier = Modifier.size(24.dp))
                        } else {
                            OutlinedButton(onClick = onLoadMore) {
                                Text("Cargar más resultados", fontSize = 13.sp)
                            }
                        }
                    }
                }
            }
        }
    }
}
