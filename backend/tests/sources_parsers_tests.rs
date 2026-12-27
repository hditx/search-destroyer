use std::sync::Arc;

use async_trait::async_trait;

use paperpulse_backend::adapters::sources::aggregator::MultiSourceAggregator;
use paperpulse_backend::adapters::sources::core_api::{parse_core_results, CoreSearchResponse};
use paperpulse_backend::adapters::sources::europe_pmc::{
    parse_europe_pmc_results, EuropePmcResponse,
};
use paperpulse_backend::adapters::sources::semantic_scholar::{parse_s2_results, S2SearchResponse};
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{Paper, PaperFormat, SearchQuery};
use paperpulse_backend::domain::ports::PaperSourcePort;

#[test]
fn test_europe_pmc_parser_extracts_pdf_and_metadata() {
    let raw = r#"{
      "resultList": {
        "result": [
          {
            "id": "39123456",
            "source": "MED",
            "pmcid": "PMC11223344",
            "doi": "10.1000/epmc.psych",
            "title": "Cognitive Resilience in Young Adults.",
            "authorList": { "author": [ { "fullName": "Elena Torres" } ] },
            "pubYear": "2026",
            "firstPublicationDate": "2026-02-14",
            "journalInfo": { "journal": { "title": "Frontiers in Psychology" } },
            "citedByCount": 9,
            "abstractText": "Longitudinal psychology study on cognitive resilience.",
            "language": "eng",
            "keywordList": { "keyword": ["Psychology", "Resilience"] },
            "fullTextUrlList": {
              "fullTextUrl": [
                { "documentStyle": "pdf", "url": "https://europepmc.org/articles/PMC11223344?pdf=render" },
                { "documentStyle": "html", "url": "https://europepmc.org/article/PMC/PMC11223344" }
              ]
            }
          }
        ]
      }
    }"#;

    let payload: EuropePmcResponse = serde_json::from_str(raw).unwrap();
    let papers = parse_europe_pmc_results(payload);
    assert_eq!(papers.len(), 1);
    assert_eq!(papers[0].id, "epmc_PMC11223344");
    assert_eq!(papers[0].format, PaperFormat::Pdf);
    assert_eq!(papers[0].language.as_deref(), Some("en"));
    assert_eq!(
        papers[0].pdf_url.as_deref(),
        Some("https://europepmc.org/articles/PMC11223344?pdf=render")
    );
    assert_eq!(papers[0].citations, 9);
}

#[test]
fn test_core_parser_extracts_download_pdf_and_doi() {
    let raw = r#"{
      "results": [
        {
          "id": 987654,
          "doi": "10.1000/core.marketing",
          "title": "Omnichannel Consumer Loyalty",
          "authors": [ { "name": "D. Rossi" } ],
          "yearPublished": 2025,
          "publishedDate": "2025-11-10T00:00:00",
          "abstract": "Study of omnichannel marketing funnels.",
          "downloadUrl": "https://core.ac.uk/download/pdf/987654.pdf",
          "sourceFulltextUrls": [ "https://repo.example.org/work/987654" ],
          "citationCount": 22,
          "fieldOfStudy": "Marketing",
          "language": { "code": "EN" }
        }
      ]
    }"#;

    let payload: CoreSearchResponse = serde_json::from_str(raw).unwrap();
    let papers = parse_core_results(payload);
    assert_eq!(papers.len(), 1);
    assert_eq!(papers[0].id, "core_987654");
    assert_eq!(papers[0].format, PaperFormat::Pdf);
    assert_eq!(
        papers[0].doi.as_deref(),
        Some("https://doi.org/10.1000/core.marketing")
    );
    assert_eq!(papers[0].language.as_deref(), Some("en"));
}

#[test]
fn test_semantic_scholar_parser_uses_tldr_fallback_when_no_abstract() {
    let raw = r#"{
      "data": [
        {
          "paperId": "abc123def456",
          "externalIds": { "DOI": "10.1000/s2.parallel" },
          "title": "Lock-Free GPU Graph Analytics",
          "authors": [ { "name": "K. Takahashi" } ],
          "year": 2026,
          "publicationDate": "2026-01-20",
          "abstract": null,
          "tldr": { "text": "A lock-free parallel GPU scheduler for irregular graphs." },
          "citationCount": 31,
          "openAccessPdf": { "url": "https://arxiv.org/pdf/2601.00001.pdf" },
          "url": "https://www.semanticscholar.org/paper/abc123def456",
          "fieldsOfStudy": [ "Computer Science" ]
        }
      ]
    }"#;

    let payload: S2SearchResponse = serde_json::from_str(raw).unwrap();
    let papers = parse_s2_results(payload);
    assert_eq!(papers.len(), 1);
    assert_eq!(papers[0].id, "s2_abc123def456");
    assert_eq!(papers[0].format, PaperFormat::Pdf);
    assert!(papers[0]
        .abstract_text
        .as_deref()
        .unwrap()
        .contains("lock-free parallel GPU"));
}

struct FailingSource;

#[async_trait]
impl PaperSourcePort for FailingSource {
    async fn fetch_recent(
        &self,
        _: Option<&str>,
        _: usize,
        _: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        Err(DomainError::ExternalSource("429 Too Many Requests".into()))
    }

    async fn search(&self, _: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        Err(DomainError::ExternalSource("429 Too Many Requests".into()))
    }

    async fn fetch_by_id(&self, _: &str) -> Result<Option<Paper>, DomainError> {
        Ok(None)
    }
}

struct StaticSource(Vec<Paper>);

#[async_trait]
impl PaperSourcePort for StaticSource {
    async fn fetch_recent(
        &self,
        _: Option<&str>,
        _: usize,
        _: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        Ok(self.0.clone())
    }

    async fn search(&self, _: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        Ok(self.0.clone())
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        Ok(self.0.iter().find(|p| p.id == paper_id).cloned())
    }
}

#[tokio::test]
async fn test_aggregator_falls_back_concurrently_and_deduplicates_doi() {
    let p_html = Paper {
        id: "doaj_1".into(),
        doi: Some("https://doi.org/10.1000/shared".into()),
        title: "Shared Paper".into(),
        authors: vec!["A".into()],
        year: 2026,
        published_date: None,
        topic: "Psychology".into(),
        topics: vec!["Psychology".into()],
        source: "DOAJ".into(),
        format: PaperFormat::Html,
        citations: 0,
        abstract_text: Some("Short".into()),
        oa_url: Some("https://example.org/p".into()),
        pdf_url: None,
        landing_url: Some("https://example.org/p".into()),
        language: Some("en".into()),
        field_tag: None,
        secondary_field_tag: None,
    };
    let mut p_pdf = p_html.clone();
    p_pdf.id = "epmc_1".into();
    p_pdf.source = "Europe PMC".into();
    p_pdf.format = PaperFormat::Pdf;
    p_pdf.pdf_url = Some("https://europepmc.org/articles/PMC1?pdf=render".into());

    let agg = MultiSourceAggregator::new(
        Arc::new(FailingSource),
        vec![
            Arc::new(StaticSource(vec![p_html])),
            Arc::new(StaticSource(vec![p_pdf])),
        ],
    );

    let res = agg.fetch_recent(Some("psychology"), 10, 1).await.unwrap();
    assert_eq!(res.len(), 1);
    assert_eq!(res[0].format, PaperFormat::Pdf);
    assert!(res[0].pdf_url.is_some());
}
