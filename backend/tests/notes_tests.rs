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
use paperpulse_backend::api::routes::build_router_with_notes;
use paperpulse_backend::domain::auth::{AuthMode, TokenService};
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{Paper, PaperContent, PdfProbeInfo, SearchQuery};
use paperpulse_backend::domain::ports::{
    ContentExtractorPort, PaperSourcePort, PdfResolverPort, PdfStreamResponse, TranslatorPort,
};
use paperpulse_backend::use_cases::note_service::NoteService;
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

async fn build_notes_app() -> Router {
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
    let note_service = Arc::new(NoteService::new(repo));
    let token_service = Arc::new(TokenService::new(
        b"notes-test-jwt-secret-32-bytes-min!".to_vec(),
    ));

    build_router_with_notes(
        paper_service,
        None,
        None,
        Some(note_service),
        token_service,
        AuthMode::Dev,
        RateLimiter::new(200, Duration::from_secs(60), false),
    )
}

#[tokio::test]
async fn test_notes_highlights_bookmarks_crud_and_multiuser_isolation() {
    let app = build_notes_app().await;

    // 1. Alice creates a note, a highlight, and a page bookmark
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(
                    r##"{"id":"note_a1","kind":"note","pageNumber":3,"body":"Idea clave sobre schedulers"}"##,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(
                    r##"{"kind":"highlight","pageNumber":1,"quoteText":"Work-stealing scales linearly","colorHex":"#a855f7"}"##,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .header("x-dev-user", "alice")
                .body(Body::from(r#"{"kind":"bookmark","pageNumber":7}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    // 2. Alice lists notes -> 3 items ordered by pageNumber ASC (1, 3, 7)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001/notes")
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
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["pageNumber"], 1);
    assert_eq!(items[1]["pageNumber"], 3);
    assert_eq!(items[2]["pageNumber"], 7);

    // 3. Bob CANNOT see, hijack ID of, or delete Alice's note
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001/notes")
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
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .header("x-dev-user", "bob")
                .body(Body::from(
                    r#"{"id":"note_a1","kind":"note","body":"Hijack"}"#,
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
                .method("DELETE")
                .uri("/v1/papers/W1001/notes/note_a1")
                .header("x-dev-user", "bob")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // 4. Alice deletes her note -> 204
    let res = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/papers/W1001/notes/note_a1")
                .header("x-dev-user", "alice")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn test_notes_security_validation() {
    let app = build_notes_app().await;

    // Empty body for note -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"kind":"note","body":"   "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid pageNumber (0) -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"kind":"bookmark","pageNumber":0}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid highlight color -> 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W1001/notes")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"kind":"highlight","quoteText":"abc","colorHex":"red"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Malicious paperId -> 400
    let res = app
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W1001:es/notes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
