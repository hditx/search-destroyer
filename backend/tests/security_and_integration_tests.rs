use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

use paperpulse_backend::adapters::persistence::sqlite_repo::SqliteRepository;
use paperpulse_backend::adapters::security::{
    parse_page_cursor, sanitize_search_term, validate_external_url, validate_paper_id,
    validate_range_header, validate_target_lang,
};
use paperpulse_backend::api::rate_limit::RateLimiter;
use paperpulse_backend::api::routes::{
    build_router, build_router_full, build_router_with_auth_mode, build_router_with_config,
};
use paperpulse_backend::domain::auth::{AuthMode, TokenService};
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{
    ArticleSection, Paper, PaperContent, PaperFormat, PdfProbeInfo, SearchQuery,
};
use paperpulse_backend::domain::ports::{
    ContentExtractorPort, PaperSourcePort, PdfResolverPort, PdfStreamResponse, TranslatorPort,
};
use paperpulse_backend::use_cases::auth_service::AuthService;
use paperpulse_backend::use_cases::paper_service::PaperService;

struct SecurityTestSource {
    papers: Vec<Paper>,
    calls: AtomicUsize,
}

impl SecurityTestSource {
    fn new(papers: Vec<Paper>) -> Self {
        Self {
            papers,
            calls: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl PaperSourcePort for SecurityTestSource {
    async fn fetch_recent(
        &self,
        _topic: Option<&str>,
        limit: usize,
        page: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let offset = page.saturating_sub(1).saturating_mul(limit);
        Ok(self
            .papers
            .iter()
            .skip(offset)
            .take(limit)
            .cloned()
            .collect())
    }

    async fn search(&self, query: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        // Assert upstream never receives unsanitized metacharacters or control chars
        assert!(!query.query.chars().any(|c| c.is_control()));
        assert!(!query.query.contains('<') && !query.query.contains('>'));
        assert!(!query.query.contains('(') && !query.query.contains(')'));
        let q = query.query.to_lowercase();
        let offset = query.page.saturating_sub(1).saturating_mul(query.limit);
        Ok(self
            .papers
            .iter()
            .filter(|p| {
                p.title.to_lowercase().contains(&q)
                    || p.topic.to_lowercase().contains(&q)
                    || p.abstract_text
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .skip(offset)
            .take(query.limit)
            .cloned()
            .collect())
    }

    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        Ok(self.papers.iter().find(|p| p.id == paper_id).cloned())
    }
}

struct StubExtractor;

#[async_trait]
impl ContentExtractorPort for StubExtractor {
    async fn extract_article(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections: vec![ArticleSection {
                heading: "1. Overview".into(),
                body: "Extracted content body.".into(),
            }],
            source_url: paper.landing_url.clone(),
            extracted_at: Utc::now(),
            is_partial_fallback: false,
            translated_to: None,
        })
    }

    async fn extract_from_pdf_url(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        self.extract_article(paper).await
    }
}

struct StubPdfResolver;

#[async_trait]
impl PdfResolverPort for StubPdfResolver {
    async fn probe_pdf(&self, _url: &str) -> Result<Option<PdfProbeInfo>, DomainError> {
        Ok(Some(PdfProbeInfo {
            content_length: Some(128_000),
            supports_range: true,
        }))
    }

    async fn stream_pdf(
        &self,
        _url: &str,
        _range_header: Option<&str>,
    ) -> Result<PdfStreamResponse, DomainError> {
        Err(DomainError::ExternalSource("stub".into()))
    }
}

struct StubTranslator;

#[async_trait]
impl TranslatorPort for StubTranslator {
    async fn translate_text(&self, text: &str, target_lang: &str) -> Result<String, DomainError> {
        Ok(format!("[{target_lang}] {text}"))
    }
}

async fn build_test_app() -> axum::Router {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let papers = vec![
        Paper {
            id: "W9001".into(),
            doi: Some("https://doi.org/10.1000/mkt".into()),
            title: "Consumer Behavior in Digital Marketing".into(),
            authors: vec!["A. Gomez".into()],
            year: 2026,
            published_date: Some("2026-05-01".into()),
            topic: "Marketing".into(),
            topics: vec!["Marketing".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Pdf,
            citations: 42,
            abstract_text: Some("Omnichannel brand loyalty study.".into()),
            oa_url: Some("https://arxiv.org/pdf/2605.00001.pdf".into()),
            pdf_url: Some("https://arxiv.org/pdf/2605.00001.pdf".into()),
            landing_url: Some("https://arxiv.org/abs/2605.00001".into()),
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
        Paper {
            id: "W9002".into(),
            doi: Some("https://doi.org/10.1000/psy".into()),
            title: "Cognitive Load in Behavioral Psychology".into(),
            authors: vec!["B. Silva".into()],
            year: 2026,
            published_date: Some("2026-04-12".into()),
            topic: "Psychology".into(),
            topics: vec!["Psychology".into()],
            source: "DOAJ".into(),
            format: PaperFormat::Html,
            citations: 15,
            abstract_text: Some("Memory load and perception analysis.".into()),
            oa_url: Some("https://example.org/psychology-paper".into()),
            pdf_url: None,
            landing_url: Some("https://example.org/psychology-paper".into()),
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
    ];

    let service = Arc::new(PaperService::new(
        Arc::new(SecurityTestSource::new(papers)),
        repo.clone(),
        repo,
        Arc::new(StubExtractor),
        Arc::new(StubPdfResolver),
        Arc::new(StubTranslator),
    ));

    build_router(service)
}

#[test]
fn test_search_sanitizer_neutralizes_injection_payloads() {
    assert_eq!(
        sanitize_search_term("marketing' OR 1=1; DROP TABLE papers;--", 200),
        "marketing OR 1=1 DROP TABLE papers --"
    );
    assert_eq!(
        sanitize_search_term("<script>alert(1)</script> psychology", 200),
        "script alert 1 /script psychology"
    );
    assert_eq!(
        sanitize_search_term("parallel\r\nHost: evil.com (cat:cs.*) [a TO z]", 200),
        "parallelHost evil.com cat cs. a TO z"
    );
    assert_eq!(sanitize_search_term("()[]{}:~^*?\\<>\"'`|&", 200), "");
}

#[test]
fn test_ssrf_blocks_all_internal_and_sneaky_targets() {
    let blocked = [
        "http://127.0.0.1/pdf",
        "http://[::1]:8080/pdf",
        "http://[::ffff:127.0.0.1]/pdf",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.5/internal.pdf",
        "http://192.168.1.1/router",
        "http://100.64.0.1/cgnat",
        "http://0.0.0.0/local",
        "http://localhost/admin",
        "http://db.internal/dump",
        "http://printer.local/status",
        "https://user:pass@arxiv.org/pdf/1234.pdf",
        "file:///etc/passwd",
        "gopher://127.0.0.1:6379/_INFO",
        "javascript:alert(1)",
    ];
    for url in blocked {
        assert!(
            validate_external_url(url).is_err(),
            "Expected SSRF guard to block: {url}"
        );
    }

    assert!(validate_external_url("https://arxiv.org/pdf/2604.01928.pdf").is_ok());
}

#[test]
fn test_paper_id_lang_and_range_validators() {
    assert!(validate_paper_id("W1001").is_ok());
    assert!(validate_paper_id("arxiv_2612.41096v1").is_ok());
    assert!(validate_paper_id("W1001:es").is_err()); // Cache-key injection blocked
    assert!(validate_paper_id("../etc/passwd").is_err());
    assert!(validate_paper_id("a".repeat(200).as_str()).is_err());

    assert_eq!(validate_target_lang("ES").unwrap(), "es");
    assert!(validate_target_lang("es&client=evil").is_err());
    assert!(validate_target_lang("../../etc").is_err());

    assert_eq!(
        validate_range_header("bytes=0-1023").unwrap(),
        "bytes=0-1023"
    );
    assert_eq!(validate_range_header("bytes=500-").unwrap(), "bytes=500-");
    assert!(validate_range_header("bytes=0-1, 2-3").is_err());
    assert!(validate_range_header("bytes=500-100").is_err());
    assert!(validate_range_header("bytes=0-10\r\nX-Evil: 1").is_err());
}

#[tokio::test]
async fn test_search_endpoint_blocks_dos_and_sanitizes_attacks() {
    let app = build_test_app().await;

    // 1. Oversized query (>250 chars) rejected with 400
    let huge = "a".repeat(300);
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/papers/search?q={huge}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 2. Symbols-only injection query rejected cleanly with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/search?q=%28%29%5B%5D%7B%7D%3A%2A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 3. Invalid yearFrom rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/search?q=marketing&yearFrom=99999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 4. SQLi payload in search does not break SQLite or crash API
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/search?q=marketing%27%20OR%201%3D1--")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_security_headers_cors_body_limit_and_id_validation() {
    let app = build_test_app().await;

    // Security headers + restricted CORS (untrusted origin must NOT receive Access-Control-Allow-Origin)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health")
                .header("Origin", "https://malicious-site.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(res.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(res.headers().get("referrer-policy").unwrap(), "no-referrer");
    assert!(res.headers().get("access-control-allow-origin").is_none());

    // Cache-key injection via paper_id containing ':' rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W9001:es/content")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Invalid translation language rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W9001/translate?target=invalid_lang")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Multi-range DoS header rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/W9001/pdf")
                .header("Range", "bytes=0-1, 2-3")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Oversized JSON body (>64 KB) rejected with 413 Payload Too Large
    let giant_body = format!(r#"{{"status":"to_read","pad":"{}"}}"#, "x".repeat(80_000));
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/library/W9001")
                .header("content-type", "application/json")
                .body(Body::from(giant_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn test_dev_auth_mode_vs_strict_jwt_mode() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let service = Arc::new(PaperService::new(
        Arc::new(SecurityTestSource::new(vec![])),
        repo.clone(),
        repo,
        Arc::new(StubExtractor),
        Arc::new(StubPdfResolver),
        Arc::new(StubTranslator),
    ));

    // 1. In Dev mode (debug builds): skips login and injects dev-local-user or valid X-Dev-User
    let dev_app = build_router_with_auth_mode(service.clone(), AuthMode::Dev);
    let res = dev_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/auth/me")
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
    assert_eq!(json["userId"], "dev-local-user");
    assert_eq!(json["isDevBypass"], true);

    let res = dev_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/auth/me")
                .header("X-Dev-User", "tester_2")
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
    assert_eq!(json["userId"], "tester_2");

    // Malicious X-Dev-User falls back safely to default dev user
    let res = dev_app
        .oneshot(
            Request::builder()
                .uri("/v1/auth/me")
                .header("X-Dev-User", "../admin;DROP")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["userId"], "dev-local-user");

    // 2. In strict Jwt mode (always enforced in release builds): anonymous requests are 401
    let jwt_app = build_router_with_auth_mode(service, AuthMode::Jwt);
    let res = jwt_app
        .oneshot(
            Request::builder()
                .uri("/v1/auth/me")
                .header("X-Dev-User", "attacker")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_pagination_cursor_and_ttl_cache() {
    assert_eq!(parse_page_cursor(None).unwrap(), 1);
    assert_eq!(parse_page_cursor(Some("3")).unwrap(), 3);
    assert!(parse_page_cursor(Some("0")).is_err());
    assert!(parse_page_cursor(Some("99")).is_err());
    assert!(parse_page_cursor(Some("abc")).is_err());

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let papers = vec![
        Paper {
            id: "P1".into(),
            doi: None,
            title: "First Page Paper".into(),
            authors: vec!["A".into()],
            year: 2026,
            published_date: None,
            topic: "Marketing".into(),
            topics: vec!["Marketing".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Pdf,
            citations: 5,
            abstract_text: None,
            oa_url: None,
            pdf_url: None,
            landing_url: None,
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
        Paper {
            id: "P2".into(),
            doi: None,
            title: "Second Page Paper".into(),
            authors: vec!["B".into()],
            year: 2026,
            published_date: None,
            topic: "Psychology".into(),
            topics: vec!["Psychology".into()],
            source: "OpenAlex".into(),
            format: PaperFormat::Html,
            citations: 3,
            abstract_text: None,
            oa_url: None,
            pdf_url: None,
            landing_url: None,
            language: Some("en".into()),
            field_tag: None,
            secondary_field_tag: None,
        },
    ];

    let source = Arc::new(SecurityTestSource::new(papers));
    let service = Arc::new(PaperService::new(
        source.clone(),
        repo.clone(),
        repo,
        Arc::new(StubExtractor),
        Arc::new(StubPdfResolver),
        Arc::new(StubTranslator),
    ));
    let app = build_router(service);

    // Invalid cursor returns 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/recent?cursor=999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Page 1 (limit=1) -> miss (cached=false), nextCursor="2", upstream calls = 1
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/recent?limit=1&cursor=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let p1: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(p1["items"][0]["id"], "P1");
    assert_eq!(p1["nextCursor"], "2");
    assert_eq!(p1["cached"], false);
    assert_eq!(source.calls.load(Ordering::SeqCst), 1);

    // Repeat Page 1 -> cache hit (cached=true), upstream calls still = 1!
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/recent?limit=1&cursor=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let p1_cached: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(p1_cached["cached"], true);
    assert_eq!(source.calls.load(Ordering::SeqCst), 1);

    // Page 2 -> fetches P2
    let res = app
        .oneshot(
            Request::builder()
                .uri("/v1/papers/recent?limit=1&cursor=2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let p2: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(p2["items"][0]["id"], "P2");
}

#[tokio::test]
async fn test_rate_limiter_enforces_429_and_exempts_health() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let service = Arc::new(PaperService::new(
        Arc::new(SecurityTestSource::new(vec![])),
        repo.clone(),
        repo,
        Arc::new(StubExtractor),
        Arc::new(StubPdfResolver),
        Arc::new(StubTranslator),
    ));
    let strict_limiter = RateLimiter::new(2, Duration::from_secs(60), false);
    let app = build_router_with_config(service, AuthMode::Dev, strict_limiter);

    // Requests 1 & 2 succeed
    for expected_remaining in ["1", "0"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/auth/me")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get("x-ratelimit-remaining").unwrap(),
            expected_remaining
        );
    }

    // Request 3 hits 429 Too Many Requests with Retry-After
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/auth/me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(res.headers().get("retry-after").is_some());

    // /health stays accessible even when rate limit is exhausted
    let res = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_jwt_register_login_refresh_logout_and_multiuser_isolation() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let papers = vec![Paper {
        id: "W9001".into(),
        doi: Some("https://doi.org/10.1000/mkt".into()),
        title: "Consumer Behavior in Digital Marketing".into(),
        authors: vec!["A. Gomez".into()],
        year: 2026,
        published_date: Some("2026-05-01".into()),
        topic: "Marketing".into(),
        topics: vec!["Marketing".into()],
        source: "OpenAlex".into(),
        format: PaperFormat::Pdf,
        citations: 42,
        abstract_text: Some("Omnichannel brand loyalty study.".into()),
        oa_url: Some("https://arxiv.org/pdf/2605.00001.pdf".into()),
        pdf_url: Some("https://arxiv.org/pdf/2605.00001.pdf".into()),
        landing_url: Some("https://arxiv.org/abs/2605.00001".into()),
        language: Some("en".into()),
        field_tag: None,
        secondary_field_tag: None,
    }];

    let token_service = Arc::new(TokenService::new(
        b"super-secret-jwt-key-32-bytes-minimum!".to_vec(),
    ));
    let auth_service = Arc::new(AuthService::new(repo.clone(), token_service.clone()));
    let service = Arc::new(PaperService::new(
        Arc::new(SecurityTestSource::new(papers)),
        repo.clone(),
        repo,
        Arc::new(StubExtractor),
        Arc::new(StubPdfResolver),
        Arc::new(StubTranslator),
    ));

    let app = build_router_full(
        service,
        Some(auth_service),
        token_service,
        AuthMode::Jwt,
        RateLimiter::new(100, Duration::from_secs(60), false),
    );

    // 1. Register User A -> 201 Created with accessToken & refreshToken
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"email":"alice@example.org","password":"StrongPassword123","displayName":"Alice"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let alice: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let alice_token = alice["accessToken"].as_str().unwrap().to_string();
    let alice_refresh = alice["refreshToken"].as_str().unwrap().to_string();

    // Duplicate email rejected with 409 Conflict
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"email":"alice@example.org","password":"StrongPassword123"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // 2. Register User B -> isolated library
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"email":"bob@example.org","password":"BobPassword123","displayName":"Bob"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let bob: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let bob_token = bob["accessToken"].as_str().unwrap().to_string();

    // 3. Alice saves W9001 to her library
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/library/W9001")
                .header("authorization", format!("Bearer {alice_token}"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"status":"read"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 4. Bob's library MUST remain empty (strict multi-user isolation!)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/library")
                .header("authorization", format!("Bearer {bob_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let bob_lib: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(bob_lib["items"].as_array().unwrap().len(), 0);

    // 5. Refresh rotates token; reusing old refresh token fails with 401
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/refresh")
                .header("content-type", "application/json")
                .body(Body::from(format!(
                    r#"{{"refreshToken":"{alice_refresh}"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let rotated: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let new_refresh = rotated["refreshToken"].as_str().unwrap().to_string();
    assert_ne!(new_refresh, alice_refresh);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/refresh")
                .header("content-type", "application/json")
                .body(Body::from(format!(
                    r#"{{"refreshToken":"{alice_refresh}"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 6. Logout revokes new refresh token
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/logout")
                .header("content-type", "application/json")
                .body(Body::from(format!(r#"{{"refreshToken":"{new_refresh}"}}"#)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/auth/refresh")
                .header("content-type", "application/json")
                .body(Body::from(format!(r#"{{"refreshToken":"{new_refresh}"}}"#)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_full_end_to_end_user_journey() {
    let app = build_test_app().await;

    // 1. Search with fieldTag enrichment
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/papers/search?q=marketing")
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
    assert_eq!(json["items"][0]["fieldTag"], "Marketing");

    // 2. Save W9001 to library -> reading -> read
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/library/W9001")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"status":"read","currentPage":10,"totalPages":10}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. Recommendations must exclude already-read W9001 and include W9002 with fieldTag
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/v1/recommendations")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let rec: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let rec_ids: Vec<&str> = rec["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["paper"]["id"].as_str())
        .collect();
    assert!(!rec_ids.contains(&"W9001"));
    assert!(rec_ids.contains(&"W9002"));

    // 4. Translate W9001 to Spanish -> cached & returned
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W9001/translate?target=es")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 5. Delete from library -> 204
    let res = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/library/W9001")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn test_dismiss_and_manual_interests_security_validation() {
    let app = build_test_app().await;

    // 1. Empty dismiss request rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/events/dismiss")
                .header("content-type", "application/json")
                .body(Body::from(r#"{}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 2. Malicious paperId with ':' cache-key injection rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/events/dismiss")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"paperId":"W9001:es","topic":"Marketing"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 3. Empty or symbol-only manual interests rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/profile/topics")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"topics":["()[]*:"]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 4. Valid manual interests succeed and isolate per user via X-Dev-User
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/v1/profile/topics")
                .header("content-type", "application/json")
                .header("x-dev-user", "user_alpha")
                .body(Body::from(r#"{"topics":["Marketing","Psicología"]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Different user still has clean cold-start profile
    let res = app
        .oneshot(
            Request::builder()
                .uri("/v1/recommendations?limit=5")
                .header("x-dev-user", "user_beta")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let rec: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(rec["topicProfile"].as_array().unwrap().len(), 4);
}
