package com.paperpulse.ui.screens

import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.paperpulse.domain.CitationFormatter
import com.paperpulse.domain.CitationStyle
import com.paperpulse.domain.model.Paper
import com.paperpulse.ui.components.TopicFilterChip
import com.paperpulse.ui.theme.PaperPulseTheme

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CitationSheet(
    papers: List<Paper>,
    headerTitle: String,
    onDismiss: () -> Unit
) {
    val ext = PaperPulseTheme.extended
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current

    var selectedStyle by remember { mutableStateOf(CitationStyle.BIBTEX) }
    var copied by remember(selectedStyle) { mutableStateOf(false) }

    val formatted = remember(papers, selectedStyle) {
        if (papers.size == 1) {
            CitationFormatter.format(papers.first(), selectedStyle)
        } else {
            CitationFormatter.formatCollection(papers, selectedStyle)
        }
    }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = if (papers.size == 1) "Citar artículo" else "Exportar citas (${papers.size} papers)",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold
            )
            Text(
                text = headerTitle,
                color = ext.textMuted,
                fontSize = 12.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                CitationStyle.entries.forEach { style ->
                    TopicFilterChip(
                        label = style.displayName,
                        selected = selectedStyle == style,
                        onClick = { selectedStyle = style }
                    )
                }
            }

            Surface(
                shape = RoundedCornerShape(12.dp),
                color = MaterialTheme.colorScheme.background,
                border = BorderStroke(1.dp, ext.border),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 90.dp, max = 220.dp)
            ) {
                Text(
                    text = formatted.ifEmpty { "No hay papers en esta colección para exportar." },
                    fontFamily = FontFamily.Monospace,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                    modifier = Modifier
                        .verticalScroll(rememberScrollState())
                        .padding(12.dp)
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Button(
                    enabled = formatted.isNotEmpty(),
                    onClick = {
                        clipboard.setText(AnnotatedString(formatted))
                        copied = true
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = if (copied) Icons.Outlined.Check else Icons.Outlined.ContentCopy,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = if (copied) " Copiado" else " Copiar",
                        fontSize = 13.sp
                    )
                }

                OutlinedButton(
                    enabled = formatted.isNotEmpty(),
                    onClick = {
                        val sendIntent = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(
                                Intent.EXTRA_SUBJECT,
                                "Citas PaperPulse (${selectedStyle.displayName})"
                            )
                            putExtra(Intent.EXTRA_TEXT, formatted)
                        }
                        context.startActivity(
                            Intent.createChooser(
                                sendIntent,
                                "Compartir citas (${selectedStyle.displayName})"
                            )
                        )
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Share,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(" Compartir .${selectedStyle.fileExtension}", fontSize = 13.sp)
                }
            }
        }
    }
}
