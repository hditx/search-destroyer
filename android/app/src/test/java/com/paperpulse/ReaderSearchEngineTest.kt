package com.paperpulse

import com.paperpulse.domain.ReaderSearchEngine
import com.paperpulse.domain.model.ArticleSection
import com.paperpulse.domain.model.PdfPageText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReaderSearchEngineTest {

    @Test
    fun searchesPdfPagesCaseInsensitivelyWithSnippets() {
        val pages = listOf(
            PdfPageText(1, "Introduction to lock-free scheduling and parallel queues."),
            PdfPageText(2, "Related work on memory coherence."),
            PdfPageText(3, "Parallel execution improves parallel throughput by 3x.")
        )

        val matches = ReaderSearchEngine.searchPdfPages(pages, "PARALLEL")
        assertEquals(2, matches.size)
        assertEquals(1, matches[0].pageNumber)
        assertEquals(1, matches[0].matchCount)
        assertEquals(3, matches[1].pageNumber)
        assertEquals(2, matches[1].matchCount)
        assertTrue(matches[1].snippet.lowercase().contains("parallel"))
    }

    @Test
    fun searchesArticleSectionsAndFindsExactHighlightRanges() {
        val sections = listOf(
            ArticleSection("Metodología", "Se aplicó un modelo bayesiano de atribución."),
            ArticleSection("Resultados", "El modelo bayesiano superó al baseline.")
        )
        val matches = ReaderSearchEngine.searchArticleSections(sections, "bayesiano")
        assertEquals(2, matches.size)
        assertEquals(0, matches[0].sectionIndex)
        assertEquals(1, matches[1].sectionIndex)

        val ranges = ReaderSearchEngine.findMatchRanges("Bayesiano y bayesiano", "bayesiano")
        assertEquals(2, ranges.size)
        assertEquals(0..8, ranges[0])
        assertEquals(12..20, ranges[1])
    }

    @Test
    fun ignoresSingleCharacterOrBlankQueries() {
        val pages = listOf(PdfPageText(1, "abc"))
        assertTrue(ReaderSearchEngine.searchPdfPages(pages, "a").isEmpty())
        assertTrue(ReaderSearchEngine.searchPdfPages(pages, "   ").isEmpty())
        assertTrue(ReaderSearchEngine.findMatchRanges("abc", "a").isEmpty())
    }
}
