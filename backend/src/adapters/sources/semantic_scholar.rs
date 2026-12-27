use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use crate::adapters::security::sanitize_search_term;
use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const S2_SEARCH_BASE: &str = "https://api.semanticscholar.org/graph/v1/paper/search";
const S2_PAPER_BASE: &str = "https://api.semanticscholar.org/graph/v1/paper";
const S2_FIELDS: &str =
    "paperId,externalIds,title,authors,year,publicationDate,abstract,citationCount,openAccessPdf,url,fieldsOfStudy,tldr";

/// Semantic Scholar Graph API adapter (supports optional SEMANTIC_SCHOLAR_API_KEY).
pub struct SemanticScholarAdapter {
    client: Client,
    api_key: Option<String>,
}

impl SemanticScholarAdapter {
    pub fn new(api_key: Option<String>) -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (Academic Open Access Reader)")
            .timeout(Duration::from_secs(18))
            .build()
            .expect("Failed to construct Semantic Scholar client");
        Self { client, api_key }
    }

    async fn query_s2(
        &self,
        q: &str,
        limit: usize,
        page: usize,
        year_from: Option<i32>,
    ) -> Result<Vec<Paper>, DomainError> {
        let page_size = limit.clamp(1, 25);
        let offset = page.saturating_sub(1).saturating_mul(page_size);

        let mut params = vec![
            ("query".to_string(), q.to_string()),
            ("limit".to_string(), page_size.to_string()),
            ("offset".to_string(), offset.to_string()),
            ("fields".to_string(), S2_FIELDS.to_string()),
            ("openAccessPdf".to_string(), String::new()),
        ];
        if let Some(y) = year_from {
            params.push(("year".to_string(), format!("{y}-")));
        }

        let mut req = self.client.get(S2_SEARCH_BASE).query(&params);
        if let Some(ref key) = self.api_key {
            if !key.trim().is_empty() {
                req = req.header("x-api-key", key.trim());
            }
        }

        let resp = req
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("Semantic Scholar error: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "Semantic Scholar devolvió HTTP {}",
                resp.status()
            )));
        }

        let payload: S2SearchResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("S2 JSON inválido: {e}")))?;

        Ok(parse_s2_results(payload))
    }
}

#[async_trait]
impl PaperSourcePort for SemanticScholarAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let q = topic
            .map(|t| sanitize_search_term(t, 120))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "parallel architecture psychology sociology marketing".to_string());
        self.query_s2(&q, limit, page, Some(2024)).await
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let mut q = sanitize_search_term(&query.query, 160);
        if q.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(ref author) = query.author {
            let clean = sanitize_search_term(author, 80);
            if !clean.is_empty() {
                q.push(' ');
                q.push_str(&clean);
            }
        }
        self.query_s2(&q, query.limit, query.page, query.year_from)
            .await
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if !paper_id.starts_with("s2_") {
            return Ok(None);
        }
        let raw = paper_id.trim_start_matches("s2_");
        if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Ok(None);
        }
        let mut req = self
            .client
            .get(format!("{S2_PAPER_BASE}/{raw}"))
            .query(&[("fields", S2_FIELDS)]);
        if let Some(ref key) = self.api_key {
            if !key.trim().is_empty() {
                req = req.header("x-api-key", key.trim());
            }
        }
        let resp = req
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("S2 lookup error: {e}")))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let item: S2Paper = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("S2 item JSON inválido: {e}")))?;
        Ok(map_s2_paper(item))
    }
}

#[derive(Debug, Deserialize)]
pub struct S2SearchResponse {
    #[serde(default)]
    pub data: Vec<S2Paper>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S2Paper {
    pub paper_id: String,
    pub external_ids: Option<S2ExternalIds>,
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Vec<S2Author>,
    pub year: Option<i32>,
    pub publication_date: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub tldr: Option<S2Tldr>,
    pub citation_count: Option<i32>,
    pub open_access_pdf: Option<S2OpenAccessPdf>,
    pub url: Option<String>,
    #[serde(default)]
    pub fields_of_study: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct S2ExternalIds {
    #[serde(rename = "DOI")]
    pub doi: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct S2Author {
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct S2Tldr {
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct S2OpenAccessPdf {
    pub url: Option<String>,
}

pub fn parse_s2_results(payload: S2SearchResponse) -> Vec<Paper> {
    payload.data.into_iter().filter_map(map_s2_paper).collect()
}

fn map_s2_paper(item: S2Paper) -> Option<Paper> {
    let title = item.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let authors: Vec<String> = item
        .authors
        .into_iter()
        .filter_map(|a| a.name)
        .take(6)
        .collect();

    let doi = item.external_ids.and_then(|e| e.doi).map(|d| {
        if d.starts_with("http") {
            d
        } else {
            format!("https://doi.org/{d}")
        }
    });

    let pdf_url = item
        .open_access_pdf
        .and_then(|o| o.url)
        .filter(|u| u.starts_with("http"));
    let landing_url = item.url.filter(|u| u.starts_with("http"));
    let oa_url = pdf_url.clone().or_else(|| landing_url.clone());

    let topics = item.fields_of_study.unwrap_or_default();
    let primary_topic = topics
        .first()
        .cloned()
        .unwrap_or_else(|| "General".to_string());

    let abstract_text = item
        .abstract_text
        .filter(|a| !a.trim().is_empty())
        .or_else(|| {
            item.tldr
                .and_then(|t| t.text)
                .filter(|s| !s.trim().is_empty())
        });

    let format = if pdf_url.is_some() {
        PaperFormat::Pdf
    } else {
        PaperFormat::Html
    };

    Some(Paper {
        id: format!("s2_{}", item.paper_id),
        doi,
        title,
        authors,
        year: item.year.unwrap_or(2025),
        published_date: item.publication_date,
        topic: primary_topic,
        topics,
        source: "Semantic Scholar".to_string(),
        format,
        citations: item.citation_count.unwrap_or(0),
        abstract_text,
        oa_url,
        pdf_url,
        landing_url,
        language: None,
        field_tag: None,
        secondary_field_tag: None,
    })
}
