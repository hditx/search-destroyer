use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperFormat {
    Pdf,
    Html,
}

impl PaperFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            PaperFormat::Pdf => "pdf",
            PaperFormat::Html => "html",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        if s.eq_ignore_ascii_case("pdf") {
            PaperFormat::Pdf
        } else {
            PaperFormat::Html
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingStatus {
    ToRead,
    Reading,
    Read,
}

impl ReadingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReadingStatus::ToRead => "to_read",
            ReadingStatus::Reading => "reading",
            ReadingStatus::Read => "read",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "to_read" => Some(ReadingStatus::ToRead),
            "reading" => Some(ReadingStatus::Reading),
            "read" => Some(ReadingStatus::Read),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionKind {
    View,
    SaveToRead,
    StartReading,
    FinishRead,
}

impl InteractionKind {
    pub fn topic_delta(&self) -> f64 {
        match self {
            InteractionKind::View => 5.0,
            InteractionKind::SaveToRead => 8.0,
            InteractionKind::StartReading => 10.0,
            InteractionKind::FinishRead => 16.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paper {
    pub id: String,
    pub doi: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
    pub year: i32,
    pub published_date: Option<String>,
    pub topic: String,
    pub topics: Vec<String>,
    pub source: String,
    pub format: PaperFormat,
    pub citations: i32,
    pub abstract_text: Option<String>,
    pub oa_url: Option<String>,
    pub pdf_url: Option<String>,
    pub landing_url: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub field_tag: Option<String>,
    #[serde(default)]
    pub secondary_field_tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntry {
    pub paper_id: String,
    pub status: ReadingStatus,
    pub progress_pct: i32,
    pub current_page: Option<i32>,
    pub total_pages: Option<i32>,
    pub updated_at: DateTime<Utc>,
    pub paper: Option<Paper>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicAffinity {
    pub topic: String,
    pub score: f64,
    pub percentage: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationItem {
    pub paper: Paper,
    pub match_score: i32,
    pub reason_topic: String,
    #[serde(default)]
    pub reason_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationsResponse {
    pub topic_profile: Vec<TopicAffinity>,
    pub items: Vec<RecommendationItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleSection {
    pub heading: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPageText {
    pub page_number: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfOutlineItem {
    pub title: String,
    pub page_number: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPageIndex {
    pub paper_id: String,
    pub total_pages: usize,
    pub pages: Vec<PdfPageText>,
    pub outline: Vec<PdfOutlineItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub term: String,
    pub definition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperSummary {
    pub paper_id: String,
    pub language: String,
    pub objective: String,
    pub methodology: String,
    pub findings: String,
    pub limitations: Option<String>,
    pub glossary: Vec<GlossaryTerm>,
    pub provider: String,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PaperContent {
    #[serde(rename_all = "camelCase")]
    Pdf {
        paper_id: String,
        pdf_endpoint: String,
        source_url: Option<String>,
        content_length: Option<u64>,
        supports_range: bool,
    },
    #[serde(rename_all = "camelCase")]
    Article {
        paper_id: String,
        title: String,
        authors: Vec<String>,
        abstract_text: Option<String>,
        sections: Vec<ArticleSection>,
        source_url: Option<String>,
        extracted_at: DateTime<Utc>,
        is_partial_fallback: bool,
        #[serde(default)]
        translated_to: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub query: String,
    pub topic: Option<String>,
    pub author: Option<String>,
    pub format: Option<PaperFormat>,
    pub year_from: Option<i32>,
    pub limit: usize,
    pub page: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginatedPapers {
    pub items: Vec<Paper>,
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub cached: bool,
}

#[derive(Debug, Clone)]
pub struct PdfProbeInfo {
    pub content_length: Option<u64>,
    pub supports_range: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperCollection {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub color_hex: Option<String>,
    pub paper_count: usize,
    pub paper_ids: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    Note,
    Highlight,
    Bookmark,
}

impl NoteKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            NoteKind::Note => "note",
            NoteKind::Highlight => "highlight",
            NoteKind::Bookmark => "bookmark",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "note" => Some(NoteKind::Note),
            "highlight" => Some(NoteKind::Highlight),
            "bookmark" => Some(NoteKind::Bookmark),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperNote {
    pub id: String,
    pub paper_id: String,
    pub kind: NoteKind,
    pub page_number: Option<i32>,
    pub section_heading: Option<String>,
    pub quote_text: Option<String>,
    pub body: Option<String>,
    pub color_hex: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
