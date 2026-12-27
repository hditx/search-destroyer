use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;
use scraper::{Html, Selector};

use crate::adapters::security::{
    safe_redirect_policy, validate_external_url, validate_external_url_async,
};
use crate::domain::error::DomainError;
use crate::domain::models::{
    ArticleSection, Paper, PaperContent, PdfOutlineItem, PdfPageIndex, PdfPageText,
};
use crate::domain::ports::ContentExtractorPort;

const MAX_HTML_BYTES: usize = 3 * 1024 * 1024; // 3 MB safety cap
const MAX_PDF_EXTRACT_BYTES: usize = 15 * 1024 * 1024; // 15 MB cap for PDF text extraction

pub struct HtmlReadabilityExtractor {
    client: Client,
}

impl HtmlReadabilityExtractor {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("PaperPulseReader/0.1 (Academic Open Access Extractor)")
            .timeout(Duration::from_secs(18))
            .redirect(safe_redirect_policy(5))
            .build()
            .expect("Failed to construct extractor client");
        Self { client }
    }
}

impl Default for HtmlReadabilityExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ContentExtractorPort for HtmlReadabilityExtractor {
    async fn extract_article(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        let target_url = paper
            .oa_url
            .as_deref()
            .or(paper.landing_url.as_deref())
            .ok_or_else(|| {
                DomainError::Extraction("El paper no tiene URL de origen para extraer".to_string())
            })?;

        let validated = validate_external_url_async(target_url).await?;
        let resp = self
            .client
            .get(validated.clone())
            .send()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error descargando HTML: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::Extraction(format!(
                "La fuente devolvió HTTP {}",
                resp.status()
            )));
        }

        let final_url = resp.url().to_string();
        validate_external_url(&final_url)?;

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error leyendo cuerpo HTML: {e}")))?;

        let slice = if bytes.len() > MAX_HTML_BYTES {
            &bytes[..MAX_HTML_BYTES]
        } else {
            &bytes[..]
        };
        let html_str = String::from_utf8_lossy(slice);
        let sections = parse_html_to_sections(&html_str);

        if sections.is_empty() {
            return Err(DomainError::Extraction(
                "No se encontraron secciones de texto legibles en el documento".to_string(),
            ));
        }

        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections,
            source_url: Some(final_url),
            extracted_at: Utc::now(),
            is_partial_fallback: false,
            translated_to: None,
        })
    }

    async fn extract_from_pdf_url(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        let pdf_url = paper.pdf_url.as_deref().ok_or_else(|| {
            DomainError::Extraction("El paper no tiene PDF para extraer texto".to_string())
        })?;
        let validated = validate_external_url_async(pdf_url).await?;

        let resp = self
            .client
            .get(validated)
            .send()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error descargando PDF: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::Extraction(format!(
                "PDF devolvió HTTP {}",
                resp.status()
            )));
        }
        let final_url = resp.url().to_string();
        validate_external_url(&final_url)?;

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error leyendo bytes PDF: {e}")))?;

        if bytes.len() < 16 || !bytes.starts_with(b"%PDF") {
            return Err(DomainError::Extraction(
                "El archivo descargado no tiene cabecera PDF válida".to_string(),
            ));
        }
        if bytes.len() > MAX_PDF_EXTRACT_BYTES {
            return Err(DomainError::Extraction(
                "El PDF supera el límite de extracción de texto".to_string(),
            ));
        }

        let unique_name = format!(
            "paperpulse_pdf_{}_{}.pdf",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let temp_path = std::env::temp_dir().join(unique_name);
        tokio::fs::write(&temp_path, &bytes)
            .await
            .map_err(|e| DomainError::Extraction(format!("Error escribiendo PDF temporal: {e}")))?;

        let mut cmd = tokio::process::Command::new("pdftotext");
        cmd.arg("-nopgbrk")
            .arg("--")
            .arg(&temp_path)
            .arg("-")
            .kill_on_drop(true);

        let output = tokio::time::timeout(Duration::from_secs(12), cmd.output()).await;

        let _ = tokio::fs::remove_file(&temp_path).await;

        let out = output
            .map_err(|_| {
                DomainError::Extraction("Tiempo límite excedido extrayendo PDF".to_string())
            })?
            .map_err(|e| DomainError::Extraction(format!("No se pudo ejecutar pdftotext: {e}")))?;
        if !out.status.success() {
            return Err(DomainError::Extraction(
                "pdftotext no pudo extraer texto del PDF".to_string(),
            ));
        }

        let raw_text = String::from_utf8_lossy(&out.stdout);
        let sections = split_plain_text_into_sections(&raw_text);
        if sections.is_empty() {
            return Err(DomainError::Extraction(
                "El PDF no contiene texto seleccionable".to_string(),
            ));
        }

        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections,
            source_url: paper
                .landing_url
                .clone()
                .filter(|u| !u.to_lowercase().ends_with(".pdf")),
            extracted_at: Utc::now(),
            is_partial_fallback: false,
            translated_to: None,
        })
    }

    async fn extract_pdf_page_index(&self, paper: &Paper) -> Result<PdfPageIndex, DomainError> {
        let pdf_url = paper.pdf_url.as_deref().ok_or_else(|| {
            DomainError::Extraction("El paper no tiene PDF para indexar páginas".to_string())
        })?;
        let validated = validate_external_url_async(pdf_url).await?;

        let resp = self
            .client
            .get(validated)
            .send()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error descargando PDF: {e}")))?;

        if !resp.status().is_success() {
            return Err(DomainError::Extraction(format!(
                "PDF devolvió HTTP {}",
                resp.status()
            )));
        }
        let final_url = resp.url().to_string();
        validate_external_url(&final_url)?;

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| DomainError::Extraction(format!("Error leyendo bytes PDF: {e}")))?;

        if bytes.len() < 16 || !bytes.starts_with(b"%PDF") {
            return Err(DomainError::Extraction(
                "El archivo descargado no tiene cabecera PDF válida".to_string(),
            ));
        }
        if bytes.len() > MAX_PDF_EXTRACT_BYTES {
            return Err(DomainError::Extraction(
                "El PDF supera el límite de indexación".to_string(),
            ));
        }

        let unique_name = format!(
            "paperpulse_pages_{}_{}.pdf",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let temp_path = std::env::temp_dir().join(unique_name);
        tokio::fs::write(&temp_path, &bytes)
            .await
            .map_err(|e| DomainError::Extraction(format!("Error escribiendo PDF temporal: {e}")))?;

        // Omit -nopgbrk so pdftotext preserves \x0c page-break markers for exact page indexing
        let mut cmd = tokio::process::Command::new("pdftotext");
        cmd.arg("--").arg(&temp_path).arg("-").kill_on_drop(true);

        let output = tokio::time::timeout(Duration::from_secs(12), cmd.output()).await;
        let _ = tokio::fs::remove_file(&temp_path).await;

        let out = output
            .map_err(|_| {
                DomainError::Extraction("Tiempo límite excedido indexando PDF".to_string())
            })?
            .map_err(|e| DomainError::Extraction(format!("No se pudo ejecutar pdftotext: {e}")))?;
        if !out.status.success() {
            return Err(DomainError::Extraction(
                "pdftotext no pudo indexar texto del PDF".to_string(),
            ));
        }

        let raw_text = String::from_utf8_lossy(&out.stdout);
        Ok(parse_pdf_pages_and_outline(&paper.id, &raw_text))
    }
}

/// Parses `pdftotext` output (delimited by form-feed `\x0c`) into per-page search text
/// and a detected Table of Contents (outline) of academic section headings.
pub fn parse_pdf_pages_and_outline(paper_id: &str, raw_with_form_feeds: &str) -> PdfPageIndex {
    let raw_pages: Vec<&str> = raw_with_form_feeds.split('\x0c').collect();
    // pdftotext normally appends a trailing form-feed after the last page
    let effective_count = if raw_pages.last().is_some_and(|s| s.trim().is_empty()) {
        raw_pages.len().saturating_sub(1)
    } else {
        raw_pages.len()
    };

    let mut pages = Vec::with_capacity(effective_count.min(120));
    let mut outline: Vec<PdfOutlineItem> = Vec::new();
    let mut seen_headings: std::collections::HashSet<String> = std::collections::HashSet::new();

    for (idx, raw_page) in raw_pages
        .into_iter()
        .take(effective_count.min(120))
        .enumerate()
    {
        let page_num = idx + 1;

        for line in raw_page.lines() {
            let trimmed = line.split_whitespace().collect::<Vec<_>>().join(" ");
            if is_academic_heading(&trimmed) {
                let key = trimmed.to_lowercase();
                if seen_headings.insert(key) && outline.len() < 32 {
                    outline.push(PdfOutlineItem {
                        title: trimmed.chars().take(90).collect(),
                        page_number: page_num,
                    });
                }
            }
        }

        let normalized: String = raw_page
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(6000)
            .collect();

        pages.push(PdfPageText {
            page_number: page_num,
            text: normalized,
        });
    }

    PdfPageIndex {
        paper_id: paper_id.to_string(),
        total_pages: pages.len(),
        pages,
        outline,
    }
}

fn is_academic_heading(line: &str) -> bool {
    let len = line.len();
    if !(4..=72).contains(&len) {
        return false;
    }
    if line.ends_with('.') || line.ends_with(',') || line.ends_with(';') {
        return false;
    }
    let lower = line.to_lowercase();
    const KNOWN_SECTIONS: &[&str] = &[
        "abstract",
        "resumen",
        "introduction",
        "introducción",
        "background",
        "related work",
        "literature review",
        "methodology",
        "methods",
        "metodología",
        "experimental setup",
        "experiments",
        "evaluation",
        "results",
        "resultados",
        "discussion",
        "discusión",
        "limitations",
        "conclusion",
        "conclusions",
        "conclusiones",
        "future work",
        "acknowledgments",
        "acknowledgements",
        "references",
        "referencias",
        "appendix",
    ];

    // Strip optional leading numbering like "1.", "2.1", "IV."
    let without_num = lower
        .trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | ' '))
        .trim();

    if KNOWN_SECTIONS.contains(&without_num) {
        return true;
    }

    // Numbered section heading like "1. Introduction" or "3.2 Parallel Architecture"
    let starts_numbered = line.chars().next().is_some_and(|c| c.is_ascii_digit())
        && line.split_whitespace().next().is_some_and(|tok| {
            tok.len() <= 5 && tok.chars().all(|c| c.is_ascii_digit() || c == '.')
        });
    if starts_numbered {
        let rest = line
            .split_whitespace()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ");
        let words = rest.split_whitespace().count();
        if (1..=8).contains(&words)
            && rest.chars().next().is_some_and(|c| c.is_uppercase())
            && !rest.contains("http")
        {
            return true;
        }
    }

    false
}

pub fn split_plain_text_into_sections(raw: &str) -> Vec<ArticleSection> {
    let blocks: Vec<String> = raw
        .split("\n\n")
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect();

    if blocks.is_empty() {
        return Vec::new();
    }

    let mut sections: Vec<ArticleSection> = Vec::new();
    let mut current_heading = "Resumen e Introducción".to_string();
    let mut current_body: Vec<String> = Vec::new();

    for block in blocks.into_iter().take(60) {
        if is_academic_heading(&block) {
            if !current_body.is_empty() {
                sections.push(ArticleSection {
                    heading: current_heading.clone(),
                    body: current_body.join("\n\n"),
                });
                current_body.clear();
            }
            current_heading = block.chars().take(90).collect();
        } else if block.len() >= 40 {
            current_body.push(block);
            if current_body.len() >= 4 {
                sections.push(ArticleSection {
                    heading: current_heading.clone(),
                    body: current_body.join("\n\n"),
                });
                current_body.clear();
                current_heading = format!("Sección {}", sections.len() + 1);
            }
        }
        if sections.len() >= 12 {
            break;
        }
    }

    if !current_body.is_empty() && sections.len() < 12 {
        sections.push(ArticleSection {
            heading: current_heading,
            body: current_body.join("\n\n"),
        });
    }

    sections
}

pub fn parse_html_to_sections(html: &str) -> Vec<ArticleSection> {
    let document = Html::parse_document(html);

    // Prefer semantic main/article container when present
    let container_selectors = ["article", "main", "[role='main']", ".article-body", "body"];
    let root_opt = container_selectors.iter().find_map(|sel_str| {
        Selector::parse(sel_str)
            .ok()
            .and_then(|sel| document.select(&sel).next())
    });

    let Some(root) = root_opt else {
        return Vec::new();
    };

    let block_selector = Selector::parse("h1, h2, h3, h4, p").expect("valid selector");
    let mut sections: Vec<ArticleSection> = Vec::new();
    let mut current_heading = "Contenido principal".to_string();
    let mut current_paragraphs: Vec<String> = Vec::new();

    for el in root.select(&block_selector) {
        let tag = el.value().name();
        let text = el
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if text.is_empty() {
            continue;
        }

        if matches!(tag, "h1" | "h2" | "h3" | "h4") {
            if !current_paragraphs.is_empty() {
                sections.push(ArticleSection {
                    heading: current_heading.clone(),
                    body: current_paragraphs.join("\n\n"),
                });
                current_paragraphs.clear();
            }
            if text.len() <= 180 {
                current_heading = text;
            }
        } else if text.len() >= 45 {
            // Skip tiny nav/cookie fragments
            current_paragraphs.push(text);
        }

        if sections.len() >= 24 {
            break;
        }
    }

    if !current_paragraphs.is_empty() {
        sections.push(ArticleSection {
            heading: current_heading,
            body: current_paragraphs.join("\n\n"),
        });
    }

    sections
}
