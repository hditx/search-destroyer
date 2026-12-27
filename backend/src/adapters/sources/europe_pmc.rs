use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use crate::adapters::security::sanitize_search_term;
use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const EUROPE_PMC_SEARCH_BASE: &str = "https://www.ebi.ac.uk/europepmc/webservices/rest/search";

/// Free, no-API-key Open Access adapter for Europe PMC
/// (strong coverage in psychology, neuroscience, behavioral sciences, sociology, and medicine).
pub struct EuropePmcAdapter {
    client: Client,
}

impl EuropePmcAdapter {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (Academic Open Access Reader)")
            .timeout(Duration::from_secs(18))
            .build()
            .expect("Failed to construct Europe PMC client");
        Self { client }
    }

    fn map_topic(topic: &str) -> &str {
        match topic.trim().to_lowercase().as_str() {
            "arquitecturas paralelas" | "arq. paralelas" => "parallel computing",
            "psicología" | "psicologia" => "psychology",
            "sociología" | "sociologia" => "sociology",
            "marketing" => "marketing consumer behavior",
            _ => topic,
        }
    }

    async fn query_epmc(
        &self,
        query_expr: &str,
        limit: usize,
        page: usize,
        sort_recent: bool,
    ) -> Result<Vec<Paper>, DomainError> {
        let page_size = limit.clamp(1, 25);
        // Europe PMC uses cursorMark for deep pagination; for bounded page 1..=5 we request
        // page * page_size (capped at 50) and slice the requested window cleanly.
        let fetch_size = (page.clamp(1, 5) * page_size).min(50);
        let offset = page.saturating_sub(1).saturating_mul(page_size);

        let mut params = vec![
            (
                "query".to_string(),
                format!("({query_expr}) AND OPEN_ACCESS:Y"),
            ),
            ("resultType".to_string(), "core".to_string()),
            ("format".to_string(), "json".to_string()),
            ("pageSize".to_string(), fetch_size.to_string()),
        ];
        if sort_recent {
            params.push(("sort".to_string(), "P_PDATE_D desc".to_string()));
        }

        let resp = self
            .client
            .get(EUROPE_PMC_SEARCH_BASE)
            .query(&params)
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("Europe PMC error: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "Europe PMC devolvió HTTP {}",
                resp.status()
            )));
        }

        let payload: EuropePmcResponse = resp
            .json()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("Europe PMC JSON inválido: {e}")))?;

        Ok(parse_europe_pmc_results(payload)
            .into_iter()
            .skip(offset)
            .take(page_size)
            .collect())
    }
}

impl Default for EuropePmcAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PaperSourcePort for EuropePmcAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let q = topic
            .map(Self::map_topic)
            .map(|t| sanitize_search_term(t, 120))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "psychology OR sociology OR marketing".to_string());
        self.query_epmc(&q, limit, page, true).await
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let clean_q = sanitize_search_term(&query.query, 160);
        if clean_q.is_empty() {
            return Ok(Vec::new());
        }
        let mut expr = clean_q;
        if let Some(ref topic) = query.topic {
            let clean_topic = sanitize_search_term(Self::map_topic(topic), 80);
            if !clean_topic.is_empty() {
                expr.push_str(&format!(" AND ({clean_topic})"));
            }
        }
        if let Some(ref author) = query.author {
            let clean_author = sanitize_search_term(author, 80);
            if !clean_author.is_empty() {
                expr.push_str(&format!(" AND AUTH:\"{clean_author}\""));
            }
        }
        if let Some(year_from) = query.year_from {
            expr.push_str(&format!(" AND PUB_YEAR:[{year_from} TO 2100]"));
        }

        self.query_epmc(&expr, query.limit, query.page, false).await
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if !paper_id.starts_with("epmc_") {
            return Ok(None);
        }
        let raw_id = paper_id.trim_start_matches("epmc_");
        if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Ok(None);
        }
        let expr = if raw_id.starts_with("PMC") {
            format!("PMCID:{raw_id}")
        } else {
            format!("EXT_ID:{raw_id}")
        };
        let list = self.query_epmc(&expr, 1, 1, false).await?;
        Ok(list.into_iter().next())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuropePmcResponse {
    pub result_list: Option<EuropePmcResultList>,
}

#[derive(Debug, Deserialize)]
pub struct EuropePmcResultList {
    #[serde(default)]
    pub result: Vec<EuropePmcItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuropePmcItem {
    pub id: Option<String>,
    pub source: Option<String>,
    pub pmcid: Option<String>,
    pub doi: Option<String>,
    pub title: Option<String>,
    pub author_list: Option<EuropePmcAuthorList>,
    pub pub_year: Option<String>,
    pub first_publication_date: Option<String>,
    pub journal_info: Option<EuropePmcJournalInfo>,
    pub cited_by_count: Option<i32>,
    pub abstract_text: Option<String>,
    pub full_text_url_list: Option<EuropePmcUrlList>,
    pub keyword_list: Option<EuropePmcKeywordList>,
    pub language: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EuropePmcAuthorList {
    #[serde(default)]
    pub author: Vec<EuropePmcAuthor>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuropePmcAuthor {
    pub full_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EuropePmcJournalInfo {
    pub journal: Option<EuropePmcJournal>,
}

#[derive(Debug, Deserialize)]
pub struct EuropePmcJournal {
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuropePmcUrlList {
    #[serde(default)]
    pub full_text_url: Vec<EuropePmcUrl>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuropePmcUrl {
    pub document_style: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EuropePmcKeywordList {
    #[serde(default)]
    pub keyword: Vec<String>,
}

pub fn parse_europe_pmc_results(payload: EuropePmcResponse) -> Vec<Paper> {
    let items = payload.result_list.map(|r| r.result).unwrap_or_default();
    items.into_iter().filter_map(map_epmc_item).collect()
}

fn map_epmc_item(item: EuropePmcItem) -> Option<Paper> {
    let title = item.title?.trim().trim_end_matches('.').to_string();
    if title.is_empty() {
        return None;
    }

    let raw_id = item
        .pmcid
        .clone()
        .or(item.id.clone())
        .filter(|s| !s.is_empty())?;
    let source_code = item.source.as_deref().unwrap_or("PMC");

    let authors: Vec<String> = item
        .author_list
        .map(|a| a.author)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.full_name)
        .take(6)
        .collect();

    let mut pdf_url: Option<String> = None;
    let mut landing_url: Option<String> = None;
    for link in item
        .full_text_url_list
        .map(|u| u.full_text_url)
        .unwrap_or_default()
    {
        let Some(url) = link.url.filter(|u| u.starts_with("http")) else {
            continue;
        };
        let is_pdf = link
            .document_style
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
            || url.to_lowercase().ends_with(".pdf");
        if is_pdf && pdf_url.is_none() {
            pdf_url = Some(url);
        } else if landing_url.is_none() {
            landing_url = Some(url);
        }
    }

    if landing_url.is_none() {
        landing_url = Some(format!(
            "https://europepmc.org/article/{source_code}/{raw_id}"
        ));
    }

    let doi = item.doi.map(|d| {
        if d.starts_with("http") {
            d
        } else {
            format!("https://doi.org/{d}")
        }
    });

    let topics: Vec<String> = item
        .keyword_list
        .map(|k| k.keyword)
        .unwrap_or_default()
        .into_iter()
        .take(4)
        .collect();
    let primary_topic = topics
        .first()
        .cloned()
        .unwrap_or_else(|| "Ciencias y Salud".to_string());

    let year = item
        .pub_year
        .as_deref()
        .and_then(|y| y.parse::<i32>().ok())
        .unwrap_or(2025);

    let journal = item
        .journal_info
        .and_then(|j| j.journal)
        .and_then(|j| j.title)
        .map(|t| format!("Europe PMC · {t}"))
        .unwrap_or_else(|| "Europe PMC".to_string());

    let oa_url = pdf_url.clone().or_else(|| landing_url.clone());
    let format = if pdf_url.is_some() {
        PaperFormat::Pdf
    } else {
        PaperFormat::Html
    };

    let language = item
        .language
        .map(|l| match l.trim().to_lowercase().as_str() {
            "eng" => "en".to_string(),
            "spa" => "es".to_string(),
            other => other.chars().take(2).collect(),
        });

    Some(Paper {
        id: format!("epmc_{raw_id}"),
        doi,
        title,
        authors,
        year,
        published_date: item.first_publication_date,
        topic: primary_topic,
        topics,
        source: journal,
        format,
        citations: item.cited_by_count.unwrap_or(0),
        abstract_text: item.abstract_text.filter(|a| !a.trim().is_empty()),
        oa_url,
        pdf_url,
        landing_url,
        language,
        field_tag: None,
        secondary_field_tag: None,
    })
}
