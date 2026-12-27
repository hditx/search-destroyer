use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;

use crate::domain::error::DomainError;
use crate::domain::models::{
    ArticleSection, LibraryEntry, Paper, PaperCollection, PaperContent, PaperNote, PaperSummary,
    PdfPageIndex, PdfProbeInfo, ReadingStatus, SearchQuery, TopicAffinity,
};

pub struct PdfStreamResponse {
    pub status_code: u16,
    pub content_type: String,
    pub content_length: Option<u64>,
    pub content_range: Option<String>,
    pub accept_ranges: Option<String>,
    pub stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
}

#[async_trait]
pub trait PaperSourcePort: Send + Sync {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError>;

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError>;

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError>;
}

#[async_trait]
pub trait LibraryRepository: Send + Sync {
    async fn upsert_paper(&self, paper: &Paper) -> Result<(), DomainError>;
    async fn get_paper(&self, paper_id: &str) -> Result<Option<Paper>, DomainError>;
    async fn list_library(
        &self,
        user_id: &str,
        status: Option<ReadingStatus>,
    ) -> Result<Vec<LibraryEntry>, DomainError>;
    async fn upsert_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
        status: ReadingStatus,
        progress_pct: i32,
        current_page: Option<i32>,
        total_pages: Option<i32>,
    ) -> Result<LibraryEntry, DomainError>;
    async fn delete_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<bool, DomainError>;
    async fn get_cached_content(&self, paper_id: &str)
        -> Result<Option<PaperContent>, DomainError>;
    async fn save_cached_content(
        &self,
        paper_id: &str,
        content: &PaperContent,
    ) -> Result<(), DomainError>;
    async fn get_cached_summary(
        &self,
        _paper_id: &str,
        _lang: &str,
    ) -> Result<Option<PaperSummary>, DomainError> {
        Ok(None)
    }
    async fn save_cached_summary(
        &self,
        _paper_id: &str,
        _lang: &str,
        _summary: &PaperSummary,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
pub trait TopicProfileRepository: Send + Sync {
    async fn record_topic_delta(
        &self,
        user_id: &str,
        topic: &str,
        delta: f64,
    ) -> Result<(), DomainError>;
    async fn get_topic_affinities(&self, user_id: &str) -> Result<Vec<TopicAffinity>, DomainError>;
    async fn reset_profile(&self, user_id: &str) -> Result<(), DomainError>;
    async fn record_dismissed_paper(
        &self,
        user_id: &str,
        paper_id: &str,
        topic: Option<&str>,
        reason: &str,
    ) -> Result<(), DomainError>;
    async fn list_dismissed_paper_ids(&self, user_id: &str) -> Result<Vec<String>, DomainError>;
    async fn set_manual_interests(
        &self,
        user_id: &str,
        topics: &[String],
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ContentExtractorPort: Send + Sync {
    async fn extract_article(&self, paper: &Paper) -> Result<PaperContent, DomainError>;
    async fn extract_from_pdf_url(&self, paper: &Paper) -> Result<PaperContent, DomainError>;
    async fn extract_pdf_page_index(&self, paper: &Paper) -> Result<PdfPageIndex, DomainError> {
        Ok(PdfPageIndex {
            paper_id: paper.id.clone(),
            total_pages: 0,
            pages: Vec::new(),
            outline: Vec::new(),
        })
    }
}

#[async_trait]
pub trait TranslatorPort: Send + Sync {
    async fn translate_text(&self, text: &str, target_lang: &str) -> Result<String, DomainError>;
}

#[async_trait]
pub trait SummarizerPort: Send + Sync {
    async fn summarize(
        &self,
        paper: &Paper,
        sections: &[ArticleSection],
        target_lang: &str,
    ) -> Result<PaperSummary, DomainError>;
}

#[async_trait]
pub trait PdfResolverPort: Send + Sync {
    async fn probe_pdf(&self, url: &str) -> Result<Option<PdfProbeInfo>, DomainError>;
    async fn stream_pdf(
        &self,
        url: &str,
        range_header: Option<&str>,
    ) -> Result<PdfStreamResponse, DomainError>;
}

#[async_trait]
pub trait CollectionRepository: Send + Sync {
    async fn list_collections(&self, user_id: &str) -> Result<Vec<PaperCollection>, DomainError>;
    async fn get_collection(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<Option<PaperCollection>, DomainError>;
    async fn create_collection(
        &self,
        user_id: &str,
        id: &str,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<PaperCollection, DomainError>;
    async fn update_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<Option<PaperCollection>, DomainError>;
    async fn delete_collection(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<bool, DomainError>;
    async fn add_paper_to_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<Option<PaperCollection>, DomainError>;
    async fn remove_paper_from_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<bool, DomainError>;
    async fn get_collection_papers(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<Option<(PaperCollection, Vec<Paper>)>, DomainError>;
}

#[async_trait]
pub trait NoteRepository: Send + Sync {
    async fn list_notes(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<Vec<PaperNote>, DomainError>;
    async fn upsert_note(&self, user_id: &str, note: &PaperNote) -> Result<PaperNote, DomainError>;
    async fn delete_note(
        &self,
        user_id: &str,
        paper_id: &str,
        note_id: &str,
    ) -> Result<bool, DomainError>;
}
