package com.paperpulse

import com.paperpulse.data.remote.AuthResponseDto
import com.paperpulse.data.remote.CollectionListDto
import com.paperpulse.data.remote.PaperContentDto
import com.paperpulse.data.remote.PaperListDto
import com.paperpulse.data.remote.PaperNoteListDto
import com.paperpulse.domain.model.NoteKind
import com.paperpulse.domain.model.OfflineState
import com.paperpulse.domain.model.PaperFormat
import com.paperpulse.domain.model.PaperSummary
import com.paperpulse.domain.model.PdfPageIndex
import com.paperpulse.domain.model.ReadingStatus
import com.paperpulse.domain.model.RecommendationsBundle
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DomainAndSerializationTest {

    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun paperListDtoMatchesRustBackendContract() {
        val raw = """
            {
              "items": [
                {
                  "id": "W1001",
                  "doi": "https://doi.org/10.1000/parallel",
                  "title": "Lock-Free Parallel Schedulers",
                  "authors": ["M. Lindqvist"],
                  "year": 2026,
                  "publishedDate": "2026-04-01",
                  "topic": "Arquitecturas Paralelas",
                  "topics": ["Arquitecturas Paralelas"],
                  "source": "OpenAlex",
                  "format": "pdf",
                  "citations": 18,
                  "abstractText": "Resumen paralelo",
                  "oaUrl": "https://arxiv.org/pdf/2604.01928.pdf",
                  "pdfUrl": "https://arxiv.org/pdf/2604.01928.pdf",
                  "landingUrl": "https://arxiv.org/abs/2604.01928",
                  "fieldTag": "Arquitecturas Paralelas"
                }
              ],
              "nextCursor": "2",
              "cached": true
            }
        """.trimIndent()

        val decoded = json.decodeFromString<PaperListDto>(raw)
        assertEquals(1, decoded.items.size)
        assertEquals("W1001", decoded.items[0].id)
        assertEquals(PaperFormat.PDF, decoded.items[0].format)
        assertEquals("2", decoded.nextCursor)
        assertTrue(decoded.cached)
    }

    @Test
    fun paperContentDtoHandlesBothPdfAndArticle() {
        val pdfJson = """
            {
              "kind": "pdf",
              "paperId": "W1001",
              "pdfEndpoint": "/v1/papers/W1001/pdf",
              "supportsRange": true
            }
        """.trimIndent()
        val pdf = json.decodeFromString<PaperContentDto>(pdfJson)
        assertEquals("pdf", pdf.kind)
        assertTrue(pdf.supportsRange)

        val articleJson = """
            {
              "kind": "article",
              "paperId": "W1002",
              "title": "Trust in Decentralized Communities",
              "authors": ["L. Okafor"],
              "sections": [{"heading": "Intro", "body": "Offline content"}],
              "isPartialFallback": false
            }
        """.trimIndent()
        val article = json.decodeFromString<PaperContentDto>(articleJson)
        assertEquals("article", article.kind)
        assertEquals(1, article.sections.size)
        assertFalse(article.isPartialFallback)
    }

    @Test
    fun authResponseDtoMatchesRustContract() {
        val raw = """
            {
              "accessToken": "eyJhbGciOiJIUzI1NiJ9.payload.sig",
              "refreshToken": "opaque_refresh_token",
              "expiresInSeconds": 3600,
              "user": {
                "id": "usr_1234",
                "email": "alice@example.org",
                "displayName": "Alice"
              }
            }
        """.trimIndent()
        val decoded = json.decodeFromString<AuthResponseDto>(raw)
        assertEquals("usr_1234", decoded.user.id)
        assertEquals("alice@example.org", decoded.user.email)
        assertEquals(3600L, decoded.expiresInSeconds)
    }

    @Test
    fun recommendationsV2AndMultiTagDeserialization() {
        val raw = """
            {
              "topicProfile": [
                {"topic": "Marketing", "score": 20.0, "percentage": 50},
                {"topic": "Psicología", "score": 20.0, "percentage": 50}
              ],
              "items": [
                {
                  "paper": {
                    "id": "W3001",
                    "title": "Consumer Behavior & Cognitive Bias",
                    "authors": ["A. Ruiz"],
                    "year": 2026,
                    "topic": "Marketing",
                    "topics": ["Marketing", "Psychology"],
                    "source": "Europe PMC",
                    "format": "pdf",
                    "citations": 42,
                    "fieldTag": "Marketing",
                    "secondaryFieldTag": "Psicología"
                  },
                  "matchScore": 94,
                  "reasonTopic": "Marketing",
                  "reasonSummary": "Cruce Marketing + Psicología · 42 citas"
                }
              ]
            }
        """.trimIndent()

        val bundle = json.decodeFromString<RecommendationsBundle>(raw)
        assertEquals(2, bundle.topicProfile.size)
        assertEquals(1, bundle.items.size)
        val rec = bundle.items[0]
        assertEquals("Marketing", rec.paper.displayFieldTag)
        assertEquals("Psicología", rec.paper.displaySecondaryFieldTag)
        assertEquals("Cruce Marketing + Psicología · 42 citas", rec.reasonSummary)

        // Duplicate secondary tag matching primary is suppressed cleanly
        val dup = rec.paper.copy(secondaryFieldTag = "Marketing")
        assertNull(dup.displaySecondaryFieldTag)
    }

    @Test
    fun collectionListDtoMatchesRustContract() {
        val raw = """
            {
              "items": [
                {
                  "id": "col_tesis_01",
                  "name": "Tesis Paralelismo",
                  "description": "Artículos de GPU y SIMD",
                  "colorHex": "#8B5CF6",
                  "paperCount": 2,
                  "paperIds": ["W1001", "W1002"],
                  "createdAt": "2026-12-27T18:00:00Z",
                  "updatedAt": "2026-12-27T18:05:00Z"
                }
              ]
            }
        """.trimIndent()
        val decoded = json.decodeFromString<CollectionListDto>(raw)
        assertEquals(1, decoded.items.size)
        assertEquals("col_tesis_01", decoded.items[0].id)
        assertEquals("#8B5CF6", decoded.items[0].colorHex)
        assertEquals(listOf("W1001", "W1002"), decoded.items[0].paperIds)
    }

    @Test
    fun paperNoteListDtoMatchesRustContract() {
        val raw = """
            {
              "items": [
                {
                  "id": "note_1",
                  "paperId": "W1001",
                  "kind": "highlight",
                  "pageNumber": 4,
                  "quoteText": "Work-stealing improves throughput",
                  "body": "Revisar tabla 2",
                  "colorHex": "#A855F7"
                }
              ]
            }
        """.trimIndent()
        val decoded = json.decodeFromString<PaperNoteListDto>(raw)
        assertEquals(1, decoded.items.size)
        assertEquals(NoteKind.HIGHLIGHT, NoteKind.fromApi(decoded.items[0].kind))
        assertEquals(4, decoded.items[0].pageNumber)
        assertEquals("#A855F7", decoded.items[0].colorHex)
    }

    @Test
    fun pdfPageIndexMatchesRustContract() {
        val raw = """
            {
              "paperId": "W1001",
              "totalPages": 2,
              "pages": [
                {"pageNumber": 1, "text": "Intro text"},
                {"pageNumber": 2, "text": "Results text"}
              ],
              "outline": [
                {"title": "1. Introduction", "pageNumber": 1},
                {"title": "2. Results", "pageNumber": 2}
              ]
            }
        """.trimIndent()
        val decoded = json.decodeFromString<PdfPageIndex>(raw)
        assertEquals("W1001", decoded.paperId)
        assertEquals(2, decoded.totalPages)
        assertEquals(2, decoded.outline.size)
        assertEquals("2. Results", decoded.outline[1].title)
    }

    @Test
    fun paperSummaryMatchesRustContract() {
        val raw = """
            {
              "paperId": "W7001",
              "language": "es",
              "objective": "Proponer un scheduler sin bloqueos.",
              "methodology": "Evaluación en 64 núcleos NUMA.",
              "findings": "Aceleración de 3.2x.",
              "limitations": "Mayor uso de memoria en cargas pequeñas.",
              "glossary": [
                {"term": "NUMA", "definition": "Acceso no uniforme a memoria."}
              ],
              "provider": "extractive",
              "generatedAt": "2026-12-27T18:00:00Z"
            }
        """.trimIndent()
        val decoded = json.decodeFromString<PaperSummary>(raw)
        assertEquals("W7001", decoded.paperId)
        assertEquals("es", decoded.language)
        assertEquals(1, decoded.glossary.size)
        assertEquals("NUMA", decoded.glossary[0].term)
    }

    @Test
    fun offlineStatesAndReadingStatusRoundTrip() {
        assertTrue(OfflineState.READY_PDF.isAvailableOffline)
        assertTrue(OfflineState.READY_ARTICLE.isAvailableOffline)
        assertTrue(OfflineState.PARTIAL_OFFLINE.isAvailableOffline)
        assertFalse(OfflineState.QUEUED.isAvailableOffline)
        assertEquals(ReadingStatus.TO_READ, ReadingStatus.fromApi("to_read"))
        assertEquals(ReadingStatus.READING, ReadingStatus.fromApi("reading"))
        assertEquals(ReadingStatus.READ, ReadingStatus.fromApi("read"))
    }
}
