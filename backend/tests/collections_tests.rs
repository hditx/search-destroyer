use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

use paperpulse_backend::adapters::persistence::sqlite_repo::SqliteRepository;
use paperpulse_backend::api::rate_limit::RateLimiter;
use paperpulse_backend::api::routes::build_router_all;
use paperpulse_backend::domain::auth::{AuthMode, TokenService};
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{
    Paper, PaperContent, PaperFormat, PdfProbeInfo, SearchQuery,
};
use paperpulse_backend::domain::ports::{
    ContentExtractorPort, LibraryRepository, PaperSourcePort, PdfResolverPort, PdfStreamResponse,
    TranslatorPort,
};
use paperpulse_backend::use_cases::citation_formatter::{
    build_bibtex_key, format_paper, safe_export_filename, CitationFormat,
};
use paperpulse_backend::use_cases::collection_service::CollectionService;
use paperpulse_backend::use_cases::paper_service::PaperService;

struct EmptySource;

#[async_trait]
impl PaperSourcePort for EmptySource {
    async fn fetch_recent(
        &self,
        _: Option<&str>,
        _: usize,
        _: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        Ok(vec![])
    }
    async fn search(&self, _: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        Ok(vec![])
    }
    async fn fetch_by_id(&self, _: &str) -> Result<Option<Paper>, DomainError> {
        Ok(None)
    }
}

struct DummyExtractor;
#[async_trait]
impl ContentExtractorPort for DummyExtractor {
    async fn extract_article(&self, _: &Paper) -> Result<PaperContent, DomainError> {
        Err(DomainError::Extraction("unused".into()))
    }
    async fn extract_from_pdf_url(&self, _: &Paper) -> Result<PaperContent, DomainError> {
        Err(DomainError::Extraction("unused".into()))
    }
}

struct DummyPdf;
#[async_trait]
impl PdfResolverPort for DummyPdf {
    async fn probe_pdf(&self, _: &str) -> Result<Option<PdfProbeInfo>, DomainError> {
        Ok(None)
    }
    async fn stream_pdf(&self, _: &str, _: Option<&str>) -> Result<PdfStreamResponse, DomainError> {
        Err(DomainError::ExternalSource("unused".into()))
    }
}

struct DummyTranslator;
#[async_trait]
impl TranslatorPort for DummyTranslator {
    async fn translate_text(&self, text: &str, _: &str) -> Result<String, DomainError> {
        Ok(text.to_string())
    }
}

async fn build_collections_app() -> Router {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let paper_service = Arc::new(PaperService::new(
        Arc::new(EmptySource),
        repo.clone(),
        repo.clone(),
        Arc::new(DummyExtractor),
        Arc::new(DummyPdf),
        Arc::new(DummyTranslator),
    ));
    let collection_service = Arc::new(CollectionService::new(repo));
    let token_service = Arc::new(TokenService::new(
        b"collections-test-jwt-secret-32-bytes!".to_vec(),
    ));

    build_router_all(
        paper_service,
        None,
        Some(collection_service),
        token_service,
        AuthMode::Dev,
        RateLimiter::new(200, Duration::from_secs(60), false),
    )
}

#[tokio::test]
async fn test_collections_crud_papers_and_multiuser_isolation() {
    let app = build_collections_app().await;

    // 1. Alice creates a collection with a client-generated offline UUID
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(
                    r##"{"id":"col_tesis_01","name":"Tesis Paralelismo","description":"Papers CUDA y SIMD","colorHex":"#8b5cf6"}"##,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let created: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(created["id"], "col_tesis_01");
    assert_eq!(created["colorHex"], "#8B5CF6");
    assert_eq!(created["paperCount"], 0);

    // 2. Alice adds W1001 and W1002 to the collection
    for pid in ["W1001", "W1002"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/v1/collections/col_tesis_01/papers/{pid}"))
                    .header("x-dev-user", "alice")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    // 3. Alice lists collections -> sees 2 papers
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/collections")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["items"][0]["paperCount"], 2);

    // 4. Bob CANNOT see, update, add papers to, hijack ID of, or delete Alice's collection
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/collections")
                .header("x-dev-user", "bob")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let bob_list: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(bob_list["items"].as_array().unwrap().is_empty());

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .header("x-dev-user", "bob")
                .body(Body::from(
                    r#"{"id":"col_tesis_01","name":"Hijack Attempt"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/collections/col_tesis_01/papers/W9999")
                .header("x-dev-user", "bob")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/collections/col_tesis_01")
                .header("x-dev-user", "bob")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // 5. Alice removes W1001, updates name, then deletes the collection
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/collections/col_tesis_01/papers/W1001")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/collections/col_tesis_01")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(
                    r##"{"name":"Tesis Paralelismo v2","colorHex":"#C026D3"}"##,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let updated: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(updated["name"], "Tesis Paralelismo v2");
    assert_eq!(updated["paperCount"], 1);

    let res = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/collections/col_tesis_01")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn test_collections_input_validation_security() {
    let app = build_collections_app().await;

    // Empty name -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"name":"   "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid hex color -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"name":"Carpeta","colorHex":"javascript:alert(1)"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid collection ID with path traversal -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"id":"../etc","name":"Carpeta"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid paperId with ':' -> 400
    let res = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/collections/col_valid/papers/W1001:es")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_collection_citation_export_formats_and_security() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let paper = Paper {
        id: "W5001".into(),
        doi: Some("https://doi.org/10.1000/parallel.2026".into()),
        title: "Lock-Free Parallel Schedulers".into(),
        authors: vec!["Maria Lindqvist".into(), "Carlos Perez".into()],
        year: 2026,
        published_date: Some("2026-04-01".into()),
        topic: "Arquitecturas Paralelas".into(),
        topics: vec!["Arquitecturas Paralelas".into()],
        source: "OpenAlex".into(),
        format: PaperFormat::Pdf,
        citations: 42,
        abstract_text: None,
        oa_url: Some("https://arxiv.org/pdf/2604.01928.pdf".into()),
        pdf_url: Some("https://arxiv.org/pdf/2604.01928.pdf".into()),
        landing_url: Some("https://arxiv.org/abs/2604.01928".into()),
        language: Some("en".into()),
        field_tag: Some("Arquitecturas Paralelas".into()),
        secondary_field_tag: None,
    };
    repo.upsert_paper(&paper).await.unwrap();

    // Pure formatter checks
    assert_eq!(build_bibtex_key(&paper), "lindqvist2026lockfree");
    assert_eq!(
        safe_export_filename("Tesis: Paralelismo / 2026!", CitationFormat::BibTex),
        "tesis_paralelismo_2026.bib"
    );
    let apa = format_paper(&paper, CitationFormat::Apa, 1);
    assert!(apa.contains("Lindqvist, M., & Perez, C. (2026)."));
    let ieee = format_paper(&paper, CitationFormat::Ieee, 1);
    assert!(ieee.starts_with("[1] Maria Lindqvist, Carlos Perez"));

    let paper_service = Arc::new(PaperService::new(
        Arc::new(EmptySource),
        repo.clone(),
        repo.clone(),
        Arc::new(DummyExtractor),
        Arc::new(DummyPdf),
        Arc::new(DummyTranslator),
    ));
    let collection_service = Arc::new(CollectionService::new(repo));
    let token_service = Arc::new(TokenService::new(
        b"collections-test-jwt-secret-32-bytes!".to_vec(),
    ));
    let app = build_router_all(
        paper_service,
        None,
        Some(collection_service),
        token_service,
        AuthMode::Dev,
        RateLimiter::new(200, Duration::from_secs(60), false),
    );

    // Create collection & add paper as alice
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/collections")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(
                    r#"{"id":"col_export_1","name":"Tesis Paralelismo"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/collections/col_export_1/papers/W5001")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Export BibTeX
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/collections/col_export_1/export?format=bibtex")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cd = res
        .headers()
        .get("content-disposition")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(cd.contains("tesis_paralelismo.bib"));
    let body = String::from_utf8(
        axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("@article{lindqvist2026lockfree,"));
    assert!(body.contains("doi = {10.1000/parallel.2026}"));

    // Export RIS
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/collections/col_export_1/export?format=ris")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ris = String::from_utf8(
        axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(ris.contains("TY  - JOUR"));
    assert!(ris.contains("DO  - 10.1000/parallel.2026"));
    assert!(ris.contains("ER  -"));

    // Cross-user isolation: bob gets 404
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/collections/col_export_1/export?format=bibtex")
                .header("x-dev-user", "bob")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // Unsupported format -> 400
    let res = app
        .oneshot(
            Request::builder()
                .uri("/v1/collections/col_export_1/export?format=evil")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
