package com.paperpulse.domain

import com.paperpulse.domain.model.Paper

enum class CitationStyle(val displayName: String, val fileExtension: String) {
    BIBTEX("BibTeX", "bib"),
    APA("APA 7", "txt"),
    IEEE("IEEE", "txt"),
    RIS("RIS", "ris")
}

object CitationFormatter {

    fun format(paper: Paper, style: CitationStyle, indexOneBased: Int = 1): String {
        return when (style) {
            CitationStyle.BIBTEX -> formatBibTex(paper)
            CitationStyle.APA -> formatApa(paper)
            CitationStyle.IEEE -> formatIeee(paper, indexOneBased)
            CitationStyle.RIS -> formatRis(paper)
        }
    }

    fun formatCollection(papers: List<Paper>, style: CitationStyle): String {
        if (papers.isEmpty()) return ""
        val separator = when (style) {
            CitationStyle.BIBTEX, CitationStyle.RIS -> "\n\n"
            CitationStyle.APA, CitationStyle.IEEE -> "\n"
        }
        return papers.mapIndexed { idx, paper ->
            format(paper, style, indexOneBased = idx + 1)
        }.joinToString(separator)
    }

    fun buildBibTexKey(paper: Paper): String {
        val lastAuthorToken = paper.authors.firstOrNull()
            ?.trim()
            ?.split(Regex("\\s+"))
            ?.lastOrNull()
            .orEmpty()
            .filter { it.isAsciiAlphaNum() }
            .lowercase()
            .ifEmpty { "paper" }

        val firstTitleWord = paper.title
            .split(Regex("\\s+"))
            .firstOrNull { word -> word.count { it.isAsciiAlphaNum() } >= 4 }
            .orEmpty()
            .filter { it.isAsciiAlphaNum() }
            .lowercase()
            .ifEmpty { "study" }

        return "$lastAuthorToken${paper.year}$firstTitleWord"
    }

    fun cleanDoi(raw: String?): String? {
        val trimmed = raw?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        val cleaned = when {
            trimmed.startsWith("https://doi.org/", ignoreCase = true) -> trimmed.substring(16)
            trimmed.startsWith("http://doi.org/", ignoreCase = true) -> trimmed.substring(15)
            trimmed.startsWith("doi:", ignoreCase = true) -> trimmed.substring(4)
            else -> trimmed
        }.trim()
        return cleaned.takeIf { it.isNotEmpty() }
    }

    private fun escapeBibTex(text: String): String =
        text.replace("{", "\\{").replace("}", "\\}")

    private fun formatBibTex(paper: Paper): String {
        val key = buildBibTexKey(paper)
        val authors = if (paper.authors.isEmpty()) "Unknown" else paper.authors.joinToString(" and ")
        val lines = mutableListOf(
            "@article{$key,",
            "  title = {${escapeBibTex(paper.title.trim())}},",
            "  author = {${escapeBibTex(authors)}},",
            "  year = {${paper.year}},",
            "  journal = {${escapeBibTex(paper.source.trim())}},"
        )
        cleanDoi(paper.doi)?.let { doi ->
            lines.add("  doi = {${escapeBibTex(doi)}},")
        }
        val url = paper.landingUrl ?: paper.oaUrl ?: paper.pdfUrl
        url?.trim()?.takeIf { it.isNotEmpty() }?.let {
            lines.add("  url = {${escapeBibTex(it)}},")
        }
        if (lines.last().endsWith(",")) {
            lines[lines.lastIndex] = lines.last().dropLast(1)
        }
        lines.add("}")
        return lines.joinToString("\n")
    }

    private fun formatRis(paper: Paper): String {
        val lines = mutableListOf("TY  - JOUR")
        lines.add("TI  - ${paper.title.trim()}")
        paper.authors.forEach { author ->
            val clean = author.trim()
            if (clean.isNotEmpty()) lines.add("AU  - $clean")
        }
        lines.add("PY  - ${paper.year}")
        lines.add("JO  - ${paper.source.trim()}")
        cleanDoi(paper.doi)?.let { lines.add("DO  - $it") }
        val url = paper.landingUrl ?: paper.oaUrl ?: paper.pdfUrl
        url?.trim()?.takeIf { it.isNotEmpty() }?.let { lines.add("UR  - $it") }
        paper.fieldTag?.trim()?.takeIf { it.isNotEmpty() }?.let { lines.add("KW  - $it") }
        lines.add("ER  -")
        return lines.joinToString("\n")
    }

    private fun formatApa(paper: Paper): String {
        val authorsRaw = when (paper.authors.size) {
            0 -> "Unknown"
            1 -> formatApaAuthor(paper.authors[0])
            2 -> "${formatApaAuthor(paper.authors[0])}, & ${formatApaAuthor(paper.authors[1])}"
            else -> {
                val headCount = minOf(paper.authors.size, 6) - 1
                val head = paper.authors.take(headCount).joinToString(", ") { formatApaAuthor(it) }
                val last = formatApaAuthor(paper.authors.last())
                "$head, & $last"
            }
        }
        val authorsStr = "${authorsRaw.trimEnd('.')}."
        val doi = cleanDoi(paper.doi)
        val tail = when {
            doi != null -> " https://doi.org/$doi"
            !paper.landingUrl.isNullOrBlank() -> " ${paper.landingUrl.trim()}"
            !paper.oaUrl.isNullOrBlank() -> " ${paper.oaUrl.trim()}"
            else -> ""
        }
        val cleanTitle = paper.title.trim().trimEnd('.')
        return "$authorsStr (${paper.year}). $cleanTitle. ${paper.source.trim()}.$tail"
    }

    private fun formatApaAuthor(raw: String): String {
        val parts = raw.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (parts.size <= 1) return raw.trim()
        val last = parts.last()
        val initials = parts.dropLast(1).mapNotNull { part ->
            part.firstOrNull()?.uppercaseChar()?.let { "$it." }
        }.joinToString(" ")
        return "$last, $initials"
    }

    private fun formatIeee(paper: Paper, indexOneBased: Int): String {
        val authorsStr = when {
            paper.authors.isEmpty() -> "Unknown"
            paper.authors.size > 3 -> "${paper.authors.first().trim()} et al."
            else -> paper.authors.joinToString(", ")
        }
        val doiPart = cleanDoi(paper.doi)?.let { ", doi: $it" } ?: ""
        val cleanTitle = paper.title.trim().trimEnd('.')
        return "[$indexOneBased] $authorsStr, \"$cleanTitle,\" ${paper.source.trim()}, ${paper.year}$doiPart."
    }

    private fun Char.isAsciiAlphaNum(): Boolean =
        (this in 'a'..'z') || (this in 'A'..'Z') || (this in '0'..'9')
}
