package com.paperpulse.domain

import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.PdfPageText

data class PdfSearchMatch(
    val pageNumber: Int,
    val matchCount: Int,
    val snippet: String
)

data class ArticleSearchMatch(
    val sectionIndex: Int,
    val heading: String,
    val matchCount: Int,
    val snippet: String
)

object ReaderSearchEngine {

    fun searchPdfPages(pages: List<PdfPageText>, rawQuery: String): List<PdfSearchMatch> {
        val query = rawQuery.trim()
        if (query.length < 2) return emptyList()

        return pages.mapNotNull { page ->
            val count = countMatchesIgnoreCase(page.text, query)
            if (count > 0) {
                PdfSearchMatch(
                    pageNumber = page.pageNumber,
                    matchCount = count,
                    snippet = buildSnippet(page.text, query)
                )
            } else {
                null
            }
        }
    }

    fun searchArticleSections(
        sections: List<ArticleSection>,
        rawQuery: String
    ): List<ArticleSearchMatch> {
        val query = rawQuery.trim()
        if (query.length < 2) return emptyList()

        return sections.mapIndexedNotNull { idx, section ->
            val combined = "${section.heading}\n${section.body}"
            val count = countMatchesIgnoreCase(combined, query)
            if (count > 0) {
                ArticleSearchMatch(
                    sectionIndex = idx,
                    heading = section.heading,
                    matchCount = count,
                    snippet = buildSnippet(section.body.ifBlank { section.heading }, query)
                )
            } else {
                null
            }
        }
    }

    fun findMatchRanges(text: String, rawQuery: String): List<IntRange> {
        val query = rawQuery.trim()
        if (query.length < 2 || text.isEmpty()) return emptyList()

        val ranges = mutableListOf<IntRange>()
        var startIndex = 0
        while (startIndex < text.length) {
            val found = text.indexOf(query, startIndex = startIndex, ignoreCase = true)
            if (found < 0) break
            ranges.add(found until (found + query.length))
            startIndex = found + query.length
        }
        return ranges
    }

    private fun countMatchesIgnoreCase(text: String, query: String): Int {
        var count = 0
        var startIndex = 0
        while (startIndex < text.length) {
            val found = text.indexOf(query, startIndex = startIndex, ignoreCase = true)
            if (found < 0) break
            count++
            startIndex = found + query.length
        }
        return count
    }

    private fun buildSnippet(text: String, query: String, radius: Int = 55): String {
        val idx = text.indexOf(query, ignoreCase = true)
        if (idx < 0) return text.take(radius * 2)
        val start = (idx - radius).coerceAtLeast(0)
        val end = (idx + query.length + radius).coerceAtMost(text.length)
        val prefix = if (start > 0) "…" else ""
        val suffix = if (end < text.length) "…" else ""
        return "$prefix${text.substring(start, end).replace('\n', ' ').trim()}$suffix"
    }
}
