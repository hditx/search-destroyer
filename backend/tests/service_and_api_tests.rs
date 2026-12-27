use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

use paperpulse_backend::adapters::extractor::html_extractor::{
    parse_html_to_sections, parse_pdf_pages_and_outline,
};
use paperpulse_backend::adapters::persistence::sqlite_repo::SqliteRepository;
use paperpulse_backend::adapters::security::validate_external_url;
use paperpulse_backend::adapters::sources::openalex::reconstruct_abstract;
use paperpulse_backend::api::routes::build_router;
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{
    ArticleSection, Paper, PaperContent, PaperFormat, PdfOutlineItem, PdfPageIndex, PdfPageText,
    PdfProbeInfo, SearchQuery,
};
use paperpulse_backend::domain::ports::{
    ContentExtractorPort, PaperSourcePort, PdfResolverPort, PdfStreamResponse, TranslatorPort,
};
use paperpulse_backend::use_cases::field_classifier::{classify_field_tag, classify_field_tags};
use paperpulse_backend::use_cases::paper_service::{deduplicate_papers, PaperService};

struct FakeSource {
    papers: Vec<Paper>,
}

#[async_trait]
impl PaperSourcePort for FakeSource {
    async fn fetch_recent(
        &self,
        topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        let offset = page.saturating_sub(1).saturating_mul(limit);
        let items = self
            .papers
            .iter()
            .filter(|p| {
                topic.is_none_or(|t| {
                    p.topic.to_lowercase().contains(&t.to_lowercase())
                        || p.topics
                            .iter()
                            .any(|x| x.to_lowercase().contains(&t.to_lowercase()))
                })
            })
            .skip(offset)
            .take(limit)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        let q = query.query.to_lowercase();
        let items = self
            .papers
            .iter()
            .filter(|p| p.title.to_lowercase().contains(&q) || p.topic.to_lowercase().contains(&q))
            .take(query.limit)
            .cloned()
            .collect();
        Ok(items)
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        Ok(self.papers.iter().find(|p| p.id == paper_id).cloned())
    }
}

struct FakeExtractor {
    fail_for_id: Option<String>,
}

#[async_trait]
impl ContentExtractorPort for FakeExtractor {
    async fn extract_article(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        if self.fail_for_id.as_deref() == Some(paper.id.as_str()) {
            return Err(DomainError::Extraction("Blocked by origin".to_string()));
        }
        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections: vec![ArticleSection {
                heading: "1. Metodología".to_string(),
                body: "Texto limpio extraído por Rust para lectura offline.".to_string(),
            }],
            source_url: paper.oa_url.clone(),
            extracted_at: Utc::now(),
            is_partial_fallback: false,
            translated_to: None,
        })
    }

    async fn extract_from_pdf_url(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections: vec![ArticleSection {
                heading: "1. Introduction".to_string(),
                body: "Parallel computing improves throughput across many cores.".to_string(),
            }],
            source_url: paper.pdf_url.clone(),
            extracted_at: Utc::now(),
            is_partial_fallback: false,
            translated_to: None,
        })
    }

    async fn extract_pdf_page_index(&self, paper: &Paper) -> Result<PdfPageIndex, DomainError> {
        Ok(PdfPageIndex {
            paper_id: paper.id.clone(),
            total_pages: 2,
            pages: vec![
                PdfPageText {
                    page_number: 1,
                    text: "1. Introduction Parallel computing scales across cores.".to_string(),
                },
                PdfPageText {
                    page_number: 2,
                    text: "2. Results Lock-free queues reduce contention.".to_string(),
                },
            ],
            outline: vec![
                PdfOutlineItem {
                    title: "1. Introduction".to_string(),
                    page_number: 1,
                },
                PdfOutlineItem {
                    title: "2. Results".to_string(),
                    page_number: 2,
                },
            ],
        })
    }
}

struct FakeTranslator;

#[async_trait]
impl TranslatorPort for FakeTranslator {
    async fn translate_text(&self, text: &str, target_lang: &str) -> Result<String, DomainError> {
        Ok(format!("[{target_lang}] {text}"))
    }
}

struct FakePdfResolver;

#[async_trait]
impl PdfResolverPort for FakePdfResolver {
    async fn probe_pdf(&self, url: &str) -> Result<Option<PdfProbeInfo>, DomainError> {
        if url.ends_with(".pdf") {
            Ok(Some(PdfProbeInfo {
                content_length: Some(512_000),
                supports_range: true,
            }))
        } else {
            Ok(None)
        }
    }

    async fn stream_pdf(
        &self,
        _url: &str,
        _range_header: Option<&str>,
    ) -> Result<PdfStreamResponse, DomainError> {
        Err(DomainError::ExternalSource("not used in unit test".into()))
    }
}

fn sample_papers() -> Vec<Paper> {
    vec![
        Paper {
            id: "W1001".into(),
            doi: Some("https://doi.org/10.1000/parallel".into()),
            title: "Lock-Free Parallel Schedulers".into(),
            authors: vec!["M. Lindqvist".into()],
            year: 2026,
            published_date: Some("2026-04-01".into()),
            topic: "Arquitecturas Paralelas".into(),
            topics: vec!["Arquitecturas Paralelas".into(), "Many-Core".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Pdf,
            citations: 18,
            abstract_text: Some("Un scheduler paralelo sin bloqueos.".into()),
            oa_url: Some("https://arxiv.org/pdf/2604.01928.pdf".into()),
            pdf_url: Some("https://arxiv.org/pdf/2604.01928.pdf".into()),
            landing_url: Some("https://arxiv.org/abs/2604.01928".into()),
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
        Paper {
            id: "W1002".into(),
            doi: Some("https://doi.org/10.1000/sociology".into()),
            title: "Trust in Decentralized Communities".into(),
            authors: vec!["L. Okafor".into()],
            year: 2026,
            published_date: Some("2026-03-20".into()),
            topic: "Sociología".into(),
            topics: vec!["Sociología".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Html,
            citations: 12,
            abstract_text: Some("Estudio sobre confianza comunitaria.".into()),
            oa_url: Some("https://example.org/sociology-article".into()),
            pdf_url: None,
            landing_url: Some("https://example.org/sociology-article".into()),
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
        Paper {
            id: "W1003".into(),
            doi: Some("https://doi.org/10.1000/marketing".into()),
            title: "Privacy-First Marketing Attribution".into(),
            authors: vec!["D. Rossi".into()],
            year: 2026,
            published_date: Some("2026-03-10".into()),
            topic: "Marketing".into(),
            topics: vec!["Marketing".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Html,
            citations: 30,
            abstract_text: Some("Modelos bayesianos sin cookies.".into()),
            oa_url: Some("https://example.org/blocked-site".into()),
            pdf_url: None,
            landing_url: Some("https://example.org/blocked-site".into()),
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
    ]
}

#[test]
fn test_openalex_abstract_reconstruction() {
    let mut idx = HashMap::new();
    idx.insert("Parallel".to_string(), vec![0]);
    idx.insert("computing".to_string(), vec![1]);
    idx.insert("scales".to_string(), vec![2]);
    assert_eq!(reconstruct_abstract(&idx), "Parallel computing scales");
}

#[test]
fn test_html_extractor_parses_sections() {
    let html = r#"
      <html><body>
        <nav><p>Menu</p></nav>
        <article>
          <h2>Introducción</h2>
          <p>Este es un párrafo suficientemente largo con contenido académico relevante para la lectura offline.</p>
          <h2>Conclusiones</h2>
          <p>Los resultados confirman que la extracción limpia facilita la lectura en dispositivos móviles sin conexión.</p>
        </article>
      </body></html>
    "#;
    let sections = parse_html_to_sections(html);
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].heading, "Introducción");
    assert_eq!(sections[1].heading, "Conclusiones");
}

#[test]
fn test_pdf_pages_and_outline_parser() {
    let raw = "Abstract\nThis paper explores parallel scheduling.\n1. Introduction\nModern CPUs scale out.\x0c2. Methodology\nWe evaluate lock-free work-stealing queues.\n3. Conclusions\nLatency drops by 40 percent.\x0c";
    let idx = parse_pdf_pages_and_outline("W1001", raw);
    assert_eq!(idx.total_pages, 2);
    assert_eq!(idx.pages[0].page_number, 1);
    assert_eq!(idx.pages[1].page_number, 2);
    assert!(idx
        .outline
        .iter()
        .any(|o| o.title == "1. Introduction" && o.page_number == 1));
    assert!(idx
        .outline
        .iter()
        .any(|o| o.title == "2. Methodology" && o.page_number == 2));
    assert!(idx
        .outline
        .iter()
        .any(|o| o.title == "3. Conclusions" && o.page_number == 2));
}

#[test]
fn test_ssrf_url_guard() {
    assert!(validate_external_url("https://arxiv.org/pdf/2604.01928.pdf").is_ok());
    assert!(validate_external_url("http://127.0.0.1:8080/secret").is_err());
    assert!(validate_external_url("http://169.254.169.254/latest/meta-data/").is_err());
    assert!(validate_external_url("http://localhost/admin").is_err());
    assert!(validate_external_url("file:///etc/passwd").is_err());
}

#[test]
fn test_field_affinity_classifier() {
    let papers = sample_papers();
    assert_eq!(classify_field_tag(&papers[0]), "Arquitecturas Paralelas");
    assert_eq!(classify_field_tag(&papers[1]), "Sociología");
    assert_eq!(classify_field_tag(&papers[2]), "Marketing");

    // Multidisciplinary paper gets both primary & secondary affinity tags
    let hybrid = Paper {
        id: "W2001".into(),
        doi: None,
        title: "Consumer Behavior and Cognitive Bias in Digital Marketing Campaigns".into(),
        authors: vec!["E. Cruz".into()],
        year: 2026,
        published_date: None,
        topic: "Marketing".into(),
        topics: vec!["Marketing".into(), "Psychology".into()],
        source: "Europe PMC".into(),
        format: PaperFormat::Pdf,
        citations: 25,
        abstract_text: Some(
            "This psychological study analyzes brand loyalty, purchase intention, and cognitive bias in online consumers."
                .into(),
        ),
        oa_url: None,
        pdf_url: None,
        landing_url: None,
        language: Some("en".into()),
        field_tag: None,
        secondary_field_tag: None,
    };
    let (primary, secondary) = classify_field_tags(&hybrid);
    assert_eq!(primary, "Marketing");
    assert_eq!(secondary.as_deref(), Some("Psicología"));

    // Pure single-field paper does not get noisy secondary tag
    let (single_primary, single_secondary) = classify_field_tags(&papers[0]);
    assert_eq!(single_primary, "Arquitecturas Paralelas");
    assert!(single_secondary.is_none());
}

#[test]
fn test_deduplication_prefers_pdf_variant() {
    let mut p_html = sample_papers()[0].clone();
    p_html.format = PaperFormat::Html;
    p_html.pdf_url = None;
    let p_pdf = sample_papers()[0].clone();

    let deduped = deduplicate_papers(vec![p_html, p_pdf]);
    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].format, PaperFormat::Pdf);
    assert!(deduped[0].pdf_url.is_some());
}

#[tokio::test]
async fn test_end_to_end_api_library_recommendations_and_offline_content() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("in-memory sqlite");

    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let service = Arc::new(PaperService::new(
        Arc::new(FakeSource {
            papers: sample_papers(),
        }),
        repo.clone(),
        repo,
        Arc::new(FakeExtractor {
            fail_for_id: Some("W1003".to_string()),
        }),
        Arc::new(FakePdfResolver),
        Arc::new(FakeTranslator),
    ));

    let app = build_router(service);

    // 1. Recent feed
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/recent")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 2. Save W1001 as Read -> boosts Arquitecturas Paralelas
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/library/W1001")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"status":"read","currentPage":14,"totalPages":14}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. Resolve PDF paper content
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001/content")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["kind"], "pdf");
    assert_eq!(json["supportsRange"], true);

    // 4. Resolve HTML paper content (extracted cleanly)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1002/content")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["kind"], "article");
    assert_eq!(json["isPartialFallback"], false);

    // 5. Resolve blocked HTML paper -> partial offline fallback still succeeds!
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1003/content")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["kind"], "article");
    assert_eq!(json["isPartialFallback"], true);

    // 6. Translate English PDF paper to Spanish -> returns translated Article and caches it
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/translate?target=es")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["kind"], "article");
    assert_eq!(json["translatedTo"], "es");
    assert!(json["title"].as_str().unwrap().starts_with("[es]"));

    // 7. Manual interests update (PUT /v1/profile/topics) + recommendations v2 with reasonSummary
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/profile/topics")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"topics":["Marketing","Sociología"]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let prof: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(prof["topicProfile"].as_array().unwrap().len(), 2);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/recommendations?limit=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let rec_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let items = rec_json["items"].as_array().unwrap();
    assert!(items.iter().any(|it| it["paper"]["id"] == "W1003"));
    assert!(items[0]["reasonSummary"].as_str().is_some());

    // 8. Negative feedback (POST /v1/events/dismiss) hides W1003 and lowers Marketing weight
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/events/dismiss")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"paperId":"W1003","topic":"Marketing","reason":"less_topic"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let after_dismiss: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let mkt_pct = after_dismiss["topicProfile"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["topic"] == "Marketing")
        .and_then(|t| t["percentage"].as_i64())
        .unwrap_or(0);
    let soc_pct = after_dismiss["topicProfile"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["topic"] == "Sociología")
        .and_then(|t| t["percentage"].as_i64())
        .unwrap_or(0);
    assert!(soc_pct > mkt_pct);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/recommendations?limit=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let rec_after: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(!rec_after["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|it| it["paper"]["id"] == "W1003"));

    // 9. PDF page index & TOC endpoint
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001/pages")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let idx_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(idx_json["totalPages"], 2);
    assert_eq!(idx_json["outline"].as_array().unwrap().len(), 2);

    // Invalid paperId rejected on /pages
    let res = app
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001:es/pages")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
