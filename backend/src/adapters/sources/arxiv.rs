use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};

use crate::adapters::security::sanitize_search_term;
use crate::domain::error::DomainError;
use crate::domain::models::{Paper, PaperFormat, SearchQuery};
use crate::domain::ports::PaperSourcePort;

const ARXIV_API_BASE: &str = "https://export.arxiv.org/api/query";

pub struct ArxivAdapter {
    client: Client,
}

impl ArxivAdapter {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulse/0.1 (Academic Open Access Reader)")
            .timeout(Duration::from_secs(18))
            .build()
            .expect("Failed to construct arXiv client");
        Self { client }
    }

    async fn query_arxiv(
        &self,
        search_expr: &str,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let page_size = limit.clamp(1, 25);
        let start = page.saturating_sub(1).saturating_mul(page_size);
        let resp = self
            .client
            .get(ARXIV_API_BASE)
            .query(&[
                ("search_query", search_expr.to_string()),
                ("sortBy", "submittedDate".to_string()),
                ("sortOrder", "descending".to_string()),
                ("start", start.to_string()),
                ("max_results", page_size.to_string()),
            ])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("arXiv request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::ExternalSource(format!(
                "arXiv devolvió HTTP {}",
                resp.status()
            )));
        }

        let xml = resp
            .text()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("arXiv body error: {e}")))?;

        Ok(parse_arxiv_atom(&xml))
    }
}

impl Default for ArxivAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PaperSourcePort for ArxivAdapter {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let expr = match topic.map(|s| s.trim().to_lowercase()).as_deref() {
            Some("arquitecturas paralelas") | Some("arq. paralelas") => {
                "cat:cs.DC OR cat:cs.AR".to_string()
            }
            Some("psicología") | Some("psicologia") => "all:psychology".to_string(),
            Some("sociología") | Some("sociologia") => "cat:cs.SI OR all:sociology".to_string(),
            Some("marketing") => "all:marketing".to_string(),
            Some(other) => format!("all:{other}"),
            None => "cat:cs.DC OR cat:cs.AR OR cat:cs.SI".to_string(),
        };
        self.query_arxiv(&expr, limit, page).await
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let clean_q = sanitize_search_term(&query.query, 160);
        if clean_q.is_empty() {
            return Ok(Vec::new());
        }
        let mut expr = format!("all:\"{clean_q}\"");
        if let Some(ref author) = query.author {
            let clean_author = sanitize_search_term(author, 80);
            if !clean_author.is_empty() {
                expr.push_str(&format!(" AND au:\"{clean_author}\""));
            }
        }
        let mut papers = self.query_arxiv(&expr, query.limit, query.page).await?;
        if let Some(year_from) = query.year_from {
            papers.retain(|p| p.year >= year_from);
        }
        Ok(papers)
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        if !paper_id.starts_with("arxiv_") {
            return Ok(None);
        }
        let raw = paper_id.trim_start_matches("arxiv_");
        if raw.is_empty()
            || !raw
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return Ok(None);
        }
        let resp = self
            .client
            .get(ARXIV_API_BASE)
            .query(&[("id_list", raw)])
            .send()
            .await
            .map_err(|e| DomainError::ExternalSource(format!("arXiv lookup failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let xml = resp.text().await.unwrap_or_default();
        Ok(parse_arxiv_atom(&xml).into_iter().next())
    }
}

fn parse_arxiv_atom(xml: &str) -> Vec<Paper> {
    let doc = Html::parse_document(xml);
    let entry_sel = Selector::parse("entry").expect("valid");
    let id_sel = Selector::parse("id").expect("valid");
    let title_sel = Selector::parse("title").expect("valid");
    let summary_sel = Selector::parse("summary").expect("valid");
    let published_sel = Selector::parse("published").expect("valid");
    let author_sel = Selector::parse("author > name").expect("valid");
    let cat_sel = Selector::parse("category").expect("valid");

    let mut out = Vec::new();
    for entry in doc.select(&entry_sel) {
        let raw_id = entry
            .select(&id_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string())
            .unwrap_or_default();
        let short_id = raw_id.rsplit('/').next().unwrap_or("").trim().to_string();
        if short_id.is_empty() {
            continue;
        }

        let title = entry
            .select(&title_sel)
            .next()
            .map(|e| {
                e.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let abstract_text = entry
            .select(&summary_sel)
            .next()
            .map(|e| {
                e.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.is_empty());

        let published = entry
            .select(&published_sel)
            .next()
            .map(|e| e.text().collect::<String>().trim().to_string());
        let year = published
            .as_deref()
            .and_then(|p| p.get(0..4))
            .and_then(|y| y.parse::<i32>().ok())
            .unwrap_or(2025);

        let authors: Vec<String> = entry
            .select(&author_sel)
            .map(|e| e.text().collect::<String>().trim().to_string())
            .filter(|s| !s.is_empty())
            .take(6)
            .collect();

        let categories: Vec<String> = entry
            .select(&cat_sel)
            .filter_map(|e| e.value().attr("term").map(map_arxiv_category))
            .take(3)
            .collect();
        let primary_topic = categories
            .first()
            .cloned()
            .unwrap_or_else(|| "Computer Science".to_string());

        let pdf_url = format!("https://arxiv.org/pdf/{short_id}.pdf");
        let landing_url = format!("https://arxiv.org/abs/{short_id}");

        out.push(Paper {
            id: format!("arxiv_{short_id}"),
            doi: None,
            title,
            authors,
            year,
            published_date: published.map(|p| p.chars().take(10).collect()),
            topic: primary_topic,
            topics: categories,
            source: "arXiv".to_string(),
            format: PaperFormat::Pdf,
            citations: 0,
            abstract_text,
            oa_url: Some(pdf_url.clone()),
            pdf_url: Some(pdf_url),
            landing_url: Some(landing_url),
            language: Some("en".to_string()),
            field_tag: None,
            secondary_field_tag: None,
        });
    }
    out
}

fn map_arxiv_category(term: &str) -> String {
    match term {
        "cs.DC" | "cs.AR" | "cs.PF" => "Arquitecturas Paralelas".to_string(),
        "cs.SI" | "physics.soc-ph" => "Sociología".to_string(),
        "q-bio.NC" | "cs.HC" => "Psicología".to_string(),
        "econ.GN" | "q-fin.EC" => "Marketing".to_string(),
        other => other.to_string(),
    }
}
