use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use crate::adapters::security::sanitize_search_term;
use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const DOAJ_SEARCH_BASE: &str = "https://doaj.org/api/search/articles";

pub struct DoajAdapter {
    client: Client,
}

impl DoajAdapter {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (Open Access Reader)")
            .timeout(Duration::from_secs(18))
            .build()
            .expect("Failed to build DOAJ HTTP client");
        Self { client }
    }

    fn map_topic(topic: &str) -> &str {
        match topic.trim().to_lowercase().as_str() {
            "arquitecturas paralelas" | "arq. paralelas" => "parallel computing architecture",
            "psicología" | "psicologia" => "psychology",
            "sociología" | "sociologia" => "sociology",
            "marketing" => "marketing",
            _ => topic,
        }
    }

    async fn query_doaj(
        &self,
        raw_query: &str,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let clean = sanitize_search_term(raw_query, 180);
        if clean.is_empty() {
            return Ok(Vec::new());
        }
        let encoded = urlencoding::encode(&clean);
        let url = format!("{DOAJ_SEARCH_BASE}/{encoded}");
        let resp = self
            .client
            .get(&url)
            .query(&[
                ("page", page.max(1).to_string()),
                ("pageSize", limit.clamp(1, 30).to_string()),
                ("sort", "year:desc".to_string()),
            ])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("DOAJ error: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "DOAJ devolvió HTTP {}",
                resp.status()
            )));
        }

        let payload: DoajResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("DOAJ JSON inválido: {e}")))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(map_doaj_to_paper)
            .collect())
    }
}

impl Default for DoajAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PaperSourcePort for DoajAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let q = topic
            .map(Self::map_topic)
            .unwrap_or("parallel computing OR psychology OR sociology OR marketing");
        self.query_doaj(q, limit, page).await
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let mut parts = vec![query.query.clone()];
        if let Some(ref topic) = query.topic {
            parts.push(Self::map_topic(topic).to_string());
        }
        if let Some(ref author) = query.author {
            if !author.trim().is_empty() {
                parts.push(author.trim().to_string());
            }
        }
        let mut papers = self
            .query_doaj(&parts.join(" "), query.limit, query.page)
            .await?;
        if let Some(year_from) = query.year_from {
            papers.retain(|p| p.year >= year_from);
        }
        Ok(papers)
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if !paper_id.starts_with("doaj_") {
            return Ok(None);
        }
        let raw_id = paper_id.trim_start_matches("doaj_");
        if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Ok(None);
        }
        let url = format!("https://doaj.org/api/articles/{raw_id}");
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("DOAJ lookup error: {e}")))?;

        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Ok(None);
        }

        let item: DoajArticle = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("DOAJ item JSON inválido: {e}")))?;

        Ok(map_doaj_to_paper(item))
    }
}

#[derive(Debug, Deserialize)]
struct DoajResponse {
    #[serde(default)]
    results: Vec<DoajArticle>,
}

#[derive(Debug, Deserialize)]
struct DoajArticle {
    id: String,
    bibjson: DoajBibJson,
}

#[derive(Debug, Deserialize)]
struct DoajBibJson {
    title: Option<String>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
    year: Option<String>,
    #[serde(default)]
    author: Vec<DoajAuthor>,
    #[serde(default)]
    identifier: Vec<DoajIdentifier>,
    #[serde(default)]
    link: Vec<DoajLink>,
    #[serde(default)]
    subject: Vec<DoajSubject>,
    #[serde(default)]
    keywords: Vec<String>,
    journal: Option<DoajJournal>,
}

#[derive(Debug, Deserialize)]
struct DoajAuthor {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DoajIdentifier {
    #[serde(rename = "type")]
    id_type: Option<String>,
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DoajLink {
    url: Option<String>,
    content_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DoajSubject {
    term: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DoajJournal {
    title: Option<String>,
    #[serde(default)]
    language: Vec<String>,
}

fn map_doaj_to_paper(article: DoajArticle) -> Option<Paper> {
    let title = article.bibjson.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let authors: Vec<String> = article
        .bibjson
        .author
        .into_iter()
        .filter_map(|a| a.name)
        .take(6)
        .collect();

    let doi = article
        .bibjson
        .identifier
        .into_iter()
        .find(|i| i.id_type.as_deref() == Some("doi"))
        .and_then(|i| i.id)
        .map(|d| {
            if d.starts_with("http") {
                d
            } else {
                format!("https://doi.org/{d}")
            }
        });

    let mut pdf_url: Option<String> = None;
    let mut landing_url: Option<String> = None;
    for link in article.bibjson.link {
        let Some(url) = link.url.filter(|u| u.starts_with("http")) else {
            continue;
        };
        let is_pdf = link
            .content_type
            .as_deref()
            .is_some_and(|ct| ct.eq_ignore_ascii_case("pdf"))
            || url.to_lowercase().ends_with(".pdf");
        if is_pdf && pdf_url.is_none() {
            pdf_url = Some(url.clone());
        } else if landing_url.is_none() {
            landing_url = Some(url.clone());
        }
    }

    if landing_url.is_none() {
        landing_url = doi.clone();
    }

    let oa_url = pdf_url.clone().or_else(|| landing_url.clone());
    let format = if pdf_url.is_some() {
        PaperFormat::Pdf
    } else {
        PaperFormat::Html
    };

    let mut topics: Vec<String> = article
        .bibjson
        .subject
        .into_iter()
        .filter_map(|s| s.term)
        .take(4)
        .collect();
    if topics.is_empty() {
        topics = article.bibjson.keywords.into_iter().take(3).collect();
    }
    let primary_topic = topics
        .first()
        .cloned()
        .unwrap_or_else(|| "Open Access".to_string());

    let year = article
        .bibjson
        .year
        .as_deref()
        .and_then(|y| y.parse::<i32>().ok())
        .unwrap_or(2025);

    let language = article
        .bibjson
        .journal
        .as_ref()
        .and_then(|j| j.language.first())
        .map(|l| l.trim().to_lowercase());

    let source = article
        .bibjson
        .journal
        .and_then(|j| j.title)
        .map(|t| format!("DOAJ · {t}"))
        .unwrap_or_else(|| "DOAJ".to_string());

    Some(Paper {
        id: format!("doaj_{}", article.id),
        doi,
        title,
        authors,
        year,
        published_date: Some(format!("{year}-01-01")),
        topic: primary_topic,
        topics,
        source,
        format,
        citations: 0,
        abstract_text: article
            .bibjson
            .abstract_text
            .filter(|a| !a.trim().is_empty()),
        oa_url,
        pdf_url,
        landing_url,
        language,
        field_tag: None,
        secondary_field_tag: None,
    })
}
