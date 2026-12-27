use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use crate::adapters::security::sanitize_search_term;
use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const CORE_API_SEARCH: &str = "https://api.core.ac.uk/v3/search/works";
const CORE_API_WORK: &str = "https://api.core.ac.uk/v3/works";

/// CORE v3 Open Access full-text repository adapter (activated when CORE_API_KEY is configured).
pub struct CoreAdapter {
    client: Client,
    api_key: String,
}

impl CoreAdapter {
    pub fn new(api_key: String) -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (Academic Open Access Reader)")
            .timeout(Duration::from_secs(18))
            .build()
            .expect("Failed to construct CORE client");
        Self { client, api_key }
    }

    async fn query_core(
        &self,
        q: &str,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let page_size = limit.clamp(1, 25);
        let offset = page.saturating_sub(1).saturating_mul(page_size);

        let resp = self
            .client
            .get(CORE_API_SEARCH)
            .bearer_auth(&self.api_key)
            .query(&[
                ("q", q.to_string()),
                ("limit", page_size.to_string()),
                ("offset", offset.to_string()),
            ])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("CORE API error: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "CORE devolvió HTTP {}",
                resp.status()
            )));
        }

        let payload: CoreSearchResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("CORE JSON inválido: {e}")))?;

        Ok(parse_core_results(payload))
    }
}

#[async_trait]
impl PaperSourcePort for CoreAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let q = topic
            .map(|t| sanitize_search_term(t, 120))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| {
                "parallel architecture OR psychology OR sociology OR marketing".to_string()
            });
        self.query_core(&q, limit, page).await
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let mut q = sanitize_search_term(&query.query, 160);
        if q.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(ref author) = query.author {
            let clean = sanitize_search_term(author, 80);
            if !clean.is_empty() {
                q.push_str(&format!(" AND authors:{clean}"));
            }
        }
        if let Some(year_from) = query.year_from {
            q.push_str(&format!(" AND yearPublished>={year_from}"));
        }
        self.query_core(&q, query.limit, query.page).await
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if !paper_id.starts_with("core_") {
            return Ok(None);
        }
        let raw = paper_id.trim_start_matches("core_");
        if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_digit()) {
            return Ok(None);
        }
        let resp = self
            .client
            .get(format!("{CORE_API_WORK}/{raw}"))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("CORE lookup error: {e}")))?;

        if !resp.status().is_success() {
            return Ok(None);
        }
        let work: CoreWork = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("CORE work JSON inválido: {e}")))?;
        Ok(map_core_work(work))
    }
}

#[derive(Debug, Deserialize)]
pub struct CoreSearchResponse {
    #[serde(default)]
    pub results: Vec<CoreWork>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreWork {
    pub id: serde_json::Value,
    pub doi: Option<String>,
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Vec<CoreAuthor>,
    pub year_published: Option<i32>,
    pub published_date: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub download_url: Option<String>,
    #[serde(default)]
    pub source_fulltext_urls: Vec<String>,
    pub citation_count: Option<i32>,
    pub field_of_study: Option<String>,
    pub language: Option<CoreLanguage>,
}

#[derive(Debug, Deserialize)]
pub struct CoreAuthor {
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CoreLanguage {
    pub code: Option<String>,
}

pub fn parse_core_results(payload: CoreSearchResponse) -> Vec<Paper> {
    payload
        .results
        .into_iter()
        .filter_map(map_core_work)
        .collect()
}

fn map_core_work(work: CoreWork) -> Option<Paper> {
    let title = work.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let id_str = match work.id {
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s,
        _ => return None,
    };

    let authors: Vec<String> = work
        .authors
        .into_iter()
        .filter_map(|a| a.name)
        .take(6)
        .collect();

    let pdf_url = work
        .download_url
        .filter(|u| u.starts_with("http"))
        .or_else(|| {
            work.source_fulltext_urls
                .iter()
                .find(|u| u.starts_with("http") && u.to_lowercase().ends_with(".pdf"))
                .cloned()
        });

    let landing_url = work
        .source_fulltext_urls
        .into_iter()
        .find(|u| u.starts_with("http") && !u.to_lowercase().ends_with(".pdf"))
        .or_else(|| Some(format!("https://core.ac.uk/works/{id_str}")));

    let doi = work.doi.map(|d| {
        if d.starts_with("http") {
            d
        } else {
            format!("https://doi.org/{d}")
        }
    });

    let primary_topic = work
        .field_of_study
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Open Access".to_string());

    let format = if pdf_url.is_some() {
        PaperFormat::Pdf
    } else {
        PaperFormat::Html
    };
    let oa_url = pdf_url.clone().or_else(|| landing_url.clone());

    Some(Paper {
        id: format!("core_{id_str}"),
        doi,
        title,
        authors,
        year: work.year_published.unwrap_or(2025),
        published_date: work.published_date.map(|d| d.chars().take(10).collect()),
        topic: primary_topic.clone(),
        topics: vec![primary_topic],
        source: "CORE".to_string(),
        format,
        citations: work.citation_count.unwrap_or(0),
        abstract_text: work.abstract_text.filter(|a| !a.trim().is_empty()),
        oa_url,
        pdf_url,
        landing_url,
        language: work
            .language
            .and_then(|l| l.code)
            .map(|c| c.trim().to_lowercase()),
        field_tag: None,
        secondary_field_tag: None,
    })
}
