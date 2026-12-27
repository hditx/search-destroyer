package com.paperpulse

import com.paperpulse.domain.CitationFormatter
import com.paperpulse.domain.CitationStyle
import com.paperpulse.domain.model.Paper
import com.paperpulse.domain.model.PaperFormat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CitationFormatterTest {

    private val samplePaper = Paper(
        id = "W1001",
        doi = "https://doi.org/10.1000/parallel.2026",
        title = "Lock-Free Parallel Schedulers for Many-Core CPUs",
        authors = listOf("Maria Lindqvist", "Carlos Perez"),
        year = 2026,
        topic = "Arquitecturas Paralelas",
        source = "OpenAlex",
        format = PaperFormat.PDF,
        landingUrl = "https://arxiv.org/abs/2604.01928",
        fieldTag = "Arquitecturas Paralelas"
    )

    @Test
    fun bibtexKeyAndCleanDoiAreNormalized() {
        assertEquals("lindqvist2026lockfree", CitationFormatter.buildBibTexKey(samplePaper))
        assertEquals("10.1000/parallel.2026", CitationFormatter.cleanDoi(samplePaper.doi))
        assertEquals("10.1000/abc", CitationFormatter.cleanDoi("doi:10.1000/abc"))
    }

    @Test
    fun formatsBibTexCorrectly() {
        val bib = CitationFormatter.format(samplePaper, CitationStyle.BIBTEX)
        assertTrue(bib.startsWith("@article{lindqvist2026lockfree,"))
        assertTrue(bib.contains("author = {Maria Lindqvist and Carlos Perez},"))
        assertTrue(bib.contains("doi = {10.1000/parallel.2026},"))
        assertTrue(bib.endsWith("}"))
    }

    @Test
    fun formatsApa7Correctly() {
        val apa = CitationFormatter.format(samplePaper, CitationStyle.APA)
        assertEquals(
            "Lindqvist, M., & Perez, C. (2026). Lock-Free Parallel Schedulers for Many-Core CPUs. OpenAlex. https://doi.org/10.1000/parallel.2026",
            apa
        )
    }

    @Test
    fun formatsIeeeWithIndexAndEtAlForManyAuthors() {
        val manyAuthors = samplePaper.copy(
            authors = listOf("A. One", "B. Two", "C. Three", "D. Four")
        )
        val ieee = CitationFormatter.format(manyAuthors, CitationStyle.IEEE, indexOneBased = 3)
        assertTrue(ieee.startsWith("[3] A. One et al., \"Lock-Free Parallel Schedulers for Many-Core CPUs,\" OpenAlex, 2026, doi: 10.1000/parallel.2026."))
    }

    @Test
    fun formatsRisAndMultiPaperCollection() {
        val second = samplePaper.copy(
            id = "W1002",
            title = "Consumer Psychology in Digital Marketing",
            authors = listOf("Elena Gomez"),
            doi = null
        )
        val ris = CitationFormatter.formatCollection(listOf(samplePaper, second), CitationStyle.RIS)
        assertTrue(ris.contains("TY  - JOUR"))
        assertTrue(ris.contains("AU  - Maria Lindqvist"))
        assertTrue(ris.contains("AU  - Elena Gomez"))
        assertTrue(ris.contains("DO  - 10.1000/parallel.2026"))
        assertEquals(2, Regex("ER {2}-").findAll(ris).count())
    }
}
