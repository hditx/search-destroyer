use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const OPENALEX_API_BASE: &str = "https://api.openalex.org/works";

pub struct OpenAlexAdapter {
    client: Client,
    polite_email: Option<String>,
    api_key: Option<String>,
}

impl OpenAlexAdapter {
    pub fn new(polite_email: Option<String>, api_key: Option<String>) -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (https://github.com/paperpulse; open-access-reader)")
            .timeout(Duration::from_secs(20))
            .build()
            .expect("Failed to construct reqwest client");

        Self {
            client,
            polite_email,
            api_key,
        }
    }

    fn map_topic_query(topic: &str) -> &str {
        match topic.trim().to_lowercase().as_str() {
            "arquitecturas paralelas" | "arq. paralelas" => "parallel computer architecture",
            "psicología" | "psicologia" => "psychology",
            "sociología" | "sociologia" => "sociology",
            "marketing" => "marketing consumer behavior",
            _ => topic,
        }
    }

    fn apply_auth_params(&self, params: &mut Vec<(String, String)>) {
        if let Some(ref email) = self.polite_email {
            if !email.trim().is_empty() {
                params.push(("mailto".to_string(), email.trim().to_string()));
            }
        }
        if let Some(ref key) = self.api_key {
            if !key.trim().is_empty() {
                params.push(("api_key".to_string(), key.trim().to_string()));
            }
        }
    }
}

#[async_trait]
impl PaperSourcePort for OpenAlexAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let mut params = vec![
            (
                "filter".to_string(),
                "is_oa:true,has_abstract:true".to_string(),
            ),
            ("sort".to_string(), "publication_date:desc".to_string()),
            ("per-page".to_string(), limit.to_string()),
            ("page".to_string(), page.max(1).to_string()),
        ];

        if let Some(t) = topic {
            params.push(("search".to_string(), Self::map_topic_query(t).to_string()));
        } else {
            // Default multidisciplinary mix for the Home feed
            params.push((
                "search".to_string(),
                "parallel architecture OR psychology OR sociology OR marketing".to_string(),
            ));
        }

        self.apply_auth_params(&mut params);

        let resp = self
            .client
            .get(OPENALEX_API_BASE)
            .query(&params)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("OpenAlex request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "OpenAlex respondió HTTP {}",
                resp.status()
            )));
        }

        let payload: OpenAlexListResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("OpenAlex JSON inválido: {e}")))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(map_work_to_paper)
            .collect())
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let mut filters = vec!["is_oa:true".to_string()];
        if let Some(year_from) = query.year_from {
            filters.push(format!("from_publication_date:{year_from}-01-01"));
        }

        let mut combined_query = match query.topic.as_deref() {
            Some(topic) => format!("{} {}", query.query, Self::map_topic_query(topic)),
            None => query.query.clone(),
        };
        if let Some(ref author) = query.author {
            if !author.trim().is_empty() {
                combined_query.push(' ');
                combined_query.push_str(author.trim());
            }
        }

        let mut params = vec![
            ("search".to_string(), combined_query),
            ("filter".to_string(), filters.join(",")),
            ("per-page".to_string(), query.limit.to_string()),
            ("page".to_string(), query.page.max(1).to_string()),
        ];
        self.apply_auth_params(&mut params);

        let resp = self
            .client
            .get(OPENALEX_API_BASE)
            .query(&params)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("OpenAlex search failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "OpenAlex búsqueda HTTP {}",
                resp.status()
            )));
        }

        let payload: OpenAlexListResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("OpenAlex JSON inválido: {e}")))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(map_work_to_paper)
            .collect())
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        let clean_id = paper_id.trim().trim_start_matches("https://openalex.org/");

        if clean_id.is_empty()
            || !clean_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Ok(None);
        }

        let url = format!("{OPENALEX_API_BASE}/{clean_id}");
        let mut params = Vec::new();
        self.apply_auth_params(&mut params);

        let resp = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("OpenAlex lookup failed: {e}")))?;

        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "OpenAlex lookup HTTP {}",
                resp.status()
            )));
        }

        let work: OpenAlexWork = resp.json().await.map_err(|e| {
            DomainError::ExternalSource(format!("OpenAlex work JSON inválido: {e}"))
        })?;

        Ok(map_work_to_paper(work))
    }
}

#[derive(Debug, Deserialize)]
struct OpenAlexListResponse {
    results: Vec<OpenAlexWork>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexWork {
    id: String,
    doi: Option<String>,
    title: Option<String>,
    publication_year: Option<i32>,
    publication_date: Option<String>,
    cited_by_count: Option<i32>,
    authorships: Option<Vec<OpenAlexAuthorship>>,
    primary_topic: Option<OpenAlexTopic>,
    topics: Option<Vec<OpenAlexTopic>>,
    open_access: Option<OpenAlexOa>,
    best_oa_location: Option<OpenAlexLocation>,
    primary_location: Option<OpenAlexLocation>,
    abstract_inverted_index: Option<HashMap<String, Vec<usize>>>,
    language: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexAuthorship {
    author: Option<OpenAlexAuthor>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexAuthor {
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexTopic {
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexOa {
    oa_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexLocation {
    pdf_url: Option<String>,
    landing_page_url: Option<String>,
    source: Option<OpenAlexSourceInfo>,
}

#[derive(Debug, Deserialize)]
struct OpenAlexSourceInfo {
    display_name: Option<String>,
}

fn map_work_to_paper(work: OpenAlexWork) -> Option<Paper> {
    let title = work.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let short_id = work.id.rsplit('/').next().unwrap_or(&work.id).to_string();

    let authors: Vec<String> = work
        .authorships
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.author.and_then(|au| au.display_name))
        .take(6)
        .collect();

    let mut topics: Vec<String> = Vec::new();
    if let Some(pt) = work.primary_topic.and_then(|t| t.display_name) {
        topics.push(pt);
    }
    for t in work.topics.unwrap_or_default() {
        if let Some(name) = t.display_name {
            if !topics.contains(&name) {
                topics.push(name);
            }
        }
    }
    let primary_topic = topics
        .first()
        .cloned()
        .unwrap_or_else(|| "General".to_string());

    let pdf_url = work
        .best_oa_location
        .as_ref()
        .and_then(|l| l.pdf_url.clone())
        .or_else(|| {
            work.primary_location
                .as_ref()
                .and_then(|l| l.pdf_url.clone())
        })
        .filter(|u| !u.trim().is_empty());

    let landing_url = work
        .best_oa_location
        .as_ref()
        .and_then(|l| l.landing_page_url.clone())
        .or_else(|| {
            work.primary_location
                .as_ref()
                .and_then(|l| l.landing_page_url.clone())
        })
        .filter(|u| !u.trim().is_empty());

    let oa_url = work
        .open_access
        .and_then(|oa| oa.oa_url)
        .filter(|u| !u.trim().is_empty())
        .or_else(|| pdf_url.clone())
        .or_else(|| landing_url.clone());

    let format = if pdf_url.is_some() {
        PaperFormat::Pdf
    } else {
        PaperFormat::Html
    };

    let source_name = work
        .best_oa_location
        .and_then(|l| l.source)
        .and_then(|s| s.display_name)
        .map(|s| format!("OpenAlex · {s}"))
        .unwrap_or_else(|| "OpenAlex".to_string());

    let abstract_text = work
        .abstract_inverted_index
        .as_ref()
        .map(reconstruct_abstract)
        .filter(|s| !s.is_empty());

    Some(Paper {
        id: short_id,
        doi: work.doi,
        title,
        authors,
        year: work.publication_year.unwrap_or(2025),
        published_date: work.publication_date,
        topic: primary_topic,
        topics,
        source: source_name,
        format,
        citations: work.cited_by_count.unwrap_or(0),
        abstract_text,
        oa_url,
        pdf_url,
        landing_url,
        language: work
            .language
            .map(|l| l.trim().to_lowercase())
            .filter(|l| !l.is_empty()),
        field_tag: None,
        secondary_field_tag: None,
    })
}

pub fn reconstruct_abstract(inverted: &HashMap<String, Vec<usize>>) -> String {
    let mut max_pos = 0usize;
    for positions in inverted.values() {
        if let Some(&m) = positions.iter().max() {
            max_pos = max_pos.max(m + 1);
        }
    }
    if max_pos == 0 {
        return String::new();
    }
    let mut words = vec![""; max_pos.min(2000)];
    for (word, positions) in inverted {
        for &pos in positions {
            if pos < words.len() {
                words[pos] = word.as_str();
            }
        }
    }
    words
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
