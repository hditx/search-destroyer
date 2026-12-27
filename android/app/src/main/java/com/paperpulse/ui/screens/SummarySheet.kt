package com.paperpulse.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material.icons.outlined.ExpandLess
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.model.GlossaryTerm
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.ui.theme.PaperPulseTheme

@Composable
fun QuickSummaryCard(
    summary: PaperSummary?,
    isLoading: Boolean,
    error: String?,
    onGenerate: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    var expanded by remember(summary != null) { mutableStateOf(summary != null) }

    Card(
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(
            1.dp,
            if (summary != null) MaterialTheme.colorScheme.primary.copy(alpha = 0.45f) else ext.border
        ),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        if (summary == null && !isLoading) {
                            onGenerate()
                        } else {
                            expanded = !expanded
                        }
                    },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = Icons.Outlined.AutoAwesome,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(18.dp)
                    )
                    Column {
                        Text(
                            text = "Resumen rápido (Objetivo · Método · Hallazgos)",
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 13.sp
                        )
                        Text(
                            text = when {
                                isLoading -> "Analizando estructura y glosario..."
                                summary != null -> "Guardado offline · ${summary.glossary.size} términos"
                                else -> "Toca para generar resumen estructurado y glosario"
                            },
                            color = ext.textMuted,
                            fontSize = 11.sp
                        )
                    }
                }

                when {
                    isLoading -> CircularProgressIndicator(
                        modifier = Modifier.size(18.dp),
                        strokeWidth = 2.dp
                    )
                    summary == null -> Button(
                        onClick = onGenerate,
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                    ) {
                        Text("Resumir", fontSize = 12.sp)
                    }
                    else -> Icon(
                        imageVector = if (expanded) Icons.Outlined.ExpandLess else Icons.Outlined.ExpandMore,
                        contentDescription = if (expanded) "Ocultar resumen" else "Ver resumen",
                        tint = ext.textMuted
                    )
                }
            }

            if (error != null) {
                Text(
                    text = error,
                    color = MaterialTheme.colorScheme.error,
                    fontSize = 12.sp
                )
            }

            AnimatedVisibility(visible = expanded && summary != null) {
                summary?.let { data ->
                    StructuredSummaryBody(summary = data)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SummaryModalSheet(
    paperTitle: String,
    summary: PaperSummary?,
    isLoading: Boolean,
    error: String?,
    onGenerate: () -> Unit,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(
                    imageVector = Icons.Outlined.AutoAwesome,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary
                )
                Column {
                    Text(
                        text = "Resumen estructurado y Glosario",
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
            }

            HorizontalDivider(color = ext.border)

            when {
                isLoading -> {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 24.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                        Text("Extrayendo objetivo, método, hallazgos y glosario...", fontSize = 13.sp)
                    }
                }
                summary != null -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 420.dp)
                            .verticalScroll(rememberScrollState())
                    ) {
                        StructuredSummaryBody(summary = summary)
                    }
                }
                else -> {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(
                            text = error
                                ?: "Genera un resumen estructurado (Objetivo, Metodología, Hallazgos) y un glosario de términos clave que se guardará offline.",
                            color = if (error != null) MaterialTheme.colorScheme.error else ext.textMuted,
                            fontSize = 13.sp
                        )
                        Button(onClick = onGenerate, modifier = Modifier.fillMaxWidth()) {
                            Text("Generar resumen estructurado")
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StructuredSummaryBody(summary: PaperSummary) {
    val ext = PaperPulseTheme.extended
    var activeTerm by remember(summary) { mutableStateOf<GlossaryTerm?>(summary.glossary.firstOrNull()) }

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SummaryBlock(label = "Objetivo", content = summary.objective)
        SummaryBlock(label = "Metodología", content = summary.methodology)
        SummaryBlock(label = "Hallazgos", content = summary.findings)
        summary.limitations?.takeIf { it.isNotBlank() }?.let { lim ->
            SummaryBlock(label = "Limitaciones", content = lim)
        }

        if (summary.glossary.isNotEmpty()) {
            HorizontalDivider(color = ext.border)
            Text(
                text = "Glosario asistido",
                fontWeight = FontWeight.SemiBold,
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.primary
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                summary.glossary.forEach { entry ->
                    val selected = activeTerm?.term == entry.term
                    Surface(
                        onClick = { activeTerm = entry },
                        shape = RoundedCornerShape(999.dp),
                        color = if (selected) MaterialTheme.colorScheme.primary else ext.surfaceSoft,
                        border = BorderStroke(
                            1.dp,
                            if (selected) MaterialTheme.colorScheme.primary else ext.border
                        )
                    ) {
                        Text(
                            text = entry.term,
                            color = if (selected) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                        )
                    }
                }
            }
            activeTerm?.let { term ->
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = ext.surfaceSoft,
                    border = BorderStroke(1.dp, ext.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp)
                    ) {
                        Text(
                            text = term.term,
                            fontWeight = FontWeight.Bold,
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.primary
                        )
                        Text(
                            text = term.definition,
                            color = ext.textMuted,
                            fontSize = 12.sp,
                            lineHeight = 17.sp
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SummaryBlock(label: String, content: String) {
    val ext = PaperPulseTheme.extended
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            text = label,
            color = MaterialTheme.colorScheme.primary,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold
        )
        Text(
            text = content,
            color = ext.textMuted,
            fontSize = 13.sp,
            lineHeight = 19.sp
        )
    }
}
