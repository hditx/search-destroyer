use crate::domain::error::DomainError;
use crate::domain::models::Paper;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CitationFormat {
    BibTex,
    Ris,
    Apa,
    Ieee,
}

impl CitationFormat {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_lowercase().as_str() {
            "" | "bibtex" | "bib" => Ok(Self::BibTex),
            "ris" => Ok(Self::Ris),
            "apa" => Ok(Self::Apa),
            "ieee" => Ok(Self::Ieee),
            other => Err(DomainError::InvalidInput(format!(
                "Formato de exportación no soportado: '{other}' (usa bibtex, ris, apa o ieee)"
            ))),
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::BibTex => "bib",
            Self::Ris => "ris",
            Self::Apa | Self::Ieee => "txt",
        }
    }

    pub fn content_type(&self) -> &'static str {
        match self {
            Self::BibTex => "application/x-bibtex; charset=utf-8",
            Self::Ris => "application/x-research-info-systems; charset=utf-8",
            Self::Apa | Self::Ieee => "text/plain; charset=utf-8",
        }
    }
}

pub fn format_collection(papers: &[Paper], format: CitationFormat) -> String {
    let sep = match format {
        CitationFormat::BibTex | CitationFormat::Ris => "\n\n",
        CitationFormat::Apa | CitationFormat::Ieee => "\n",
    };
    papers
        .iter()
        .enumerate()
        .map(|(idx, p)| format_paper(p, format, idx + 1))
        .collect::<Vec<_>>()
        .join(sep)
}

pub fn format_paper(paper: &Paper, format: CitationFormat, index_one_based: usize) -> String {
    match format {
        CitationFormat::BibTex => format_bibtex(paper),
        CitationFormat::Ris => format_ris(paper),
        CitationFormat::Apa => format_apa(paper),
        CitationFormat::Ieee => format_ieee(paper, index_one_based),
    }
}

pub fn build_bibtex_key(paper: &Paper) -> String {
    let author_part = paper
        .authors
        .first()
        .and_then(|a| a.split_whitespace().last())
        .unwrap_or("paper")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    let title_word = paper
        .title
        .split_whitespace()
        .find(|w| w.chars().filter(|c| c.is_ascii_alphanumeric()).count() >= 4)
        .unwrap_or("study")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    let base_author = if author_part.is_empty() {
        "paper".to_string()
    } else {
        author_part
    };
    let base_title = if title_word.is_empty() {
        "study".to_string()
    } else {
        title_word
    };
    format!("{base_author}{}{base_title}", paper.year)
}

pub fn clean_doi(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_prefix("https://doi.org/")
        .or_else(|| trimmed.strip_prefix("http://doi.org/"))
        .or_else(|| trimmed.strip_prefix("doi:"))
        .unwrap_or(trimmed)
        .trim();
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

fn escape_bibtex(text: &str) -> String {
    text.replace('{', "\\{").replace('}', "\\}")
}

fn format_bibtex(paper: &Paper) -> String {
    let key = build_bibtex_key(paper);
    let authors = if paper.authors.is_empty() {
        "Unknown".to_string()
    } else {
        paper.authors.join(" and ")
    };
    let mut lines = vec![
        format!("@article{{{key},"),
        format!("  title = {{{}}},", escape_bibtex(&paper.title)),
        format!("  author = {{{}}},", escape_bibtex(&authors)),
        format!("  year = {{{}}},", paper.year),
        format!("  journal = {{{}}},", escape_bibtex(&paper.source)),
    ];
    if let Some(doi) = clean_doi(paper.doi.as_deref()) {
        lines.push(format!("  doi = {{{}}},", escape_bibtex(&doi)));
    }
    if let Some(url) = paper
        .landing_url
        .as_deref()
        .or(paper.oa_url.as_deref())
        .or(paper.pdf_url.as_deref())
    {
        lines.push(format!("  url = {{{}}},", escape_bibtex(url)));
    }
    if let Some(last) = lines.last_mut() {
        if last.ends_with(',') {
            last.pop();
        }
    }
    lines.push("}".to_string());
    lines.join("\n")
}

fn format_ris(paper: &Paper) -> String {
    let mut lines = vec!["TY  - JOUR".to_string()];
    lines.push(format!("TI  - {}", paper.title.trim()));
    for author in &paper.authors {
        let a = author.trim();
        if !a.is_empty() {
            lines.push(format!("AU  - {a}"));
        }
    }
    lines.push(format!("PY  - {}", paper.year));
    lines.push(format!("JO  - {}", paper.source.trim()));
    if let Some(doi) = clean_doi(paper.doi.as_deref()) {
        lines.push(format!("DO  - {doi}"));
    }
    if let Some(url) = paper
        .landing_url
        .as_deref()
        .or(paper.oa_url.as_deref())
        .or(paper.pdf_url.as_deref())
    {
        lines.push(format!("UR  - {}", url.trim()));
    }
    if let Some(tag) = paper.field_tag.as_deref() {
        lines.push(format!("KW  - {}", tag.trim()));
    }
    lines.push("ER  -".to_string());
    lines.join("\n")
}

fn format_apa(paper: &Paper) -> String {
    let authors_raw = match paper.authors.len() {
        0 => "Unknown".to_string(),
        1 => format_apa_author(&paper.authors[0]),
        2 => format!(
            "{}, & {}",
            format_apa_author(&paper.authors[0]),
            format_apa_author(&paper.authors[1])
        ),
        _ => {
            let head: Vec<String> = paper
                .authors
                .iter()
                .take(paper.authors.len().min(6) - 1)
                .map(|a| format_apa_author(a))
                .collect();
            let last = format_apa_author(paper.authors.last().unwrap());
            format!("{}, & {last}", head.join(", "))
        }
    };
    let authors_str = format!("{}.", authors_raw.trim_end_matches('.'));
    let tail = if let Some(doi) = clean_doi(paper.doi.as_deref()) {
        format!(" https://doi.org/{doi}")
    } else if let Some(url) = paper.landing_url.as_deref().or(paper.oa_url.as_deref()) {
        format!(" {url}")
    } else {
        String::new()
    };
    format!(
        "{authors_str} ({}). {}. {}.{}",
        paper.year,
        paper.title.trim().trim_end_matches('.'),
        paper.source.trim(),
        tail
    )
}

fn format_apa_author(raw: &str) -> String {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() <= 1 {
        return raw.trim().to_string();
    }
    let last = parts.last().unwrap();
    let initials: Vec<String> = parts[..parts.len() - 1]
        .iter()
        .filter_map(|p| p.chars().next())
        .map(|c| format!("{}.", c.to_uppercase()))
        .collect();
    format!("{last}, {}", initials.join(" "))
}

fn format_ieee(paper: &Paper, index_one_based: usize) -> String {
    let authors_str = if paper.authors.is_empty() {
        "Unknown".to_string()
    } else if paper.authors.len() > 3 {
        format!("{} et al.", paper.authors[0].trim())
    } else {
        paper.authors.join(", ")
    };
    let doi_part = clean_doi(paper.doi.as_deref())
        .map(|d| format!(", doi: {d}"))
        .unwrap_or_default();
    format!(
        "[{index_one_based}] {authors_str}, \"{},\" {}, {}{doi_part}.",
        paper.title.trim().trim_end_matches('.'),
        paper.source.trim(),
        paper.year
    )
}

/// Generates a safe ASCII filename for HTTP Content-Disposition headers.
pub fn safe_export_filename(collection_name: &str, format: CitationFormat) -> String {
    let slug: String = collection_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let clean = if slug.is_empty() {
        "paperpulse_collection".to_string()
    } else {
        slug.chars().take(48).collect()
    };
    format!("{clean}.{}", format.extension())
}
