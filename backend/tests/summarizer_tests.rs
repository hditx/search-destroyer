use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

use paperpulse_backend::adapters::persistence::sqlite_repo::SqliteRepository;
use paperpulse_backend::adapters::summarizer::{build_extractive_summary, HybridSummarizer};
use paperpulse_backend::api::routes::build_router;
use paperpulse_backend::domain::error::DomainError;
use paperpulse_backend::domain::models::{
    ArticleSection, Paper, PaperContent, PaperFormat, PdfProbeInfo, SearchQuery,
};
use paperpulse_backend::domain::ports::{
    ContentExtractorPort, LibraryRepository, PaperSourcePort, PdfResolverPort, PdfStreamResponse,
    TranslatorPort,
};
use paperpulse_backend::use_cases::paper_service::PaperService;

struct StaticSource(Paper);

#[async_trait]
impl PaperSourcePort for StaticSource {
    async fn fetch_recent(
        &self,
        _: Option<&str>,
        _: usize,
        _: usize,
    ) -> Result<Vec<Paper>, DomainError> {
        Ok(vec![self.0.clone()])
    }
    async fn search(&self, _: &SearchQuery) -> Result<Vec<Paper>, DomainError> {
        Ok(vec![self.0.clone()])
    }
    async fn fetch_by_id(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        Ok((self.0.id == paper_id).then(|| self.0.clone()))
    }
}

struct CountingExtractor {
    calls: AtomicUsize,
}

#[async_trait]
impl ContentExtractorPort for CountingExtractor {
    async fn extract_article(&self, paper: &Paper) -> Result<PaperContent, DomainError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(PaperContent::Article {
            paper_id: paper.id.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            abstract_text: paper.abstract_text.clone(),
            sections: vec![
                ArticleSection {
                    heading: "Methodology".to_string(),
                    body: "Our experimental architecture uses lock-free work-stealing queues evaluated on 64-core NUMA hardware with Parallel Task Graph (PTG) partitioning.".to_string(),
                },
                ArticleSection {
                    heading: "Results".to_string(),
                    body: "Results demonstrate a 3.4x throughput speedup and significant tail-latency reduction across benchmarks. Limitations include memory overhead on tiny workloads.".to_string(),
                },
            ],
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

struct StubPdf;
#[async_trait]
impl PdfResolverPort for StubPdf {
    async fn probe_pdf(&self, _: &str) -> Result<Option<PdfProbeInfo>, DomainError> {
        Ok(None)
    }
    async fn stream_pdf(&self, _: &str, _: Option<&str>) -> Result<PdfStreamResponse, DomainError> {
        Err(DomainError::ExternalSource("unused".into()))
    }
}

struct PassthroughTranslator;
#[async_trait]
impl TranslatorPort for PassthroughTranslator {
    async fn translate_text(&self, text: &str, target_lang: &str) -> Result<String, DomainError> {
        Ok(format!("[{target_lang}] {text}"))
    }
}

fn sample_parallel_paper() -> Paper {
    Paper {
        id: "W7001".into(),
        doi: Some("https://doi.org/10.1000/ptg".into()),
        title: "Lock-Free Work-Stealing Schedulers on NUMA".into(),
        authors: vec!["M. Lindqvist".into()],
        year: 2026,
        published_date: Some("2026-04-01".into()),
        topic: "Arquitecturas Paralelas".into(),
        topics: vec!["Arquitecturas Paralelas".into()],
        source: "OpenAlex".into(),
        format: PaperFormat::Html,
        citations: 38,
        abstract_text: Some(
            "This paper proposes a lock-free work-stealing scheduler for many-core NUMA systems."
                .into(),
        ),
        oa_url: Some("https://example.org/ptg".into()),
        pdf_url: None,
        landing_url: Some("https://example.org/ptg".into()),
        language: Some("en".into()),
        field_tag: Some("Arquitecturas Paralelas".into()),
        secondary_field_tag: None,
    }
}

#[test]
fn test_extractive_summarizer_and_glossary_extraction() {
    let paper = sample_parallel_paper();
    let sections = vec![
        ArticleSection {
            heading: "Methodology".into(),
            body: "We evaluate our algorithm using a Parallel Task Graph (PTG) benchmark suite on 64 cores.".into(),
        },
        ArticleSection {
            heading: "Results".into(),
            body: "Our results demonstrate 3.2x higher throughput. However, limitations appear under low concurrency.".into(),
        },
    ];

    let summary = build_extractive_summary(&paper, &sections, "es");
    assert_eq!(summary.provider, "extractive");
    assert!(summary.objective.contains("proposes"));
    assert!(summary.methodology.contains("algorithm"));
    assert!(summary.findings.contains("results demonstrate"));
    assert!(summary
        .limitations
        .as_deref()
        .unwrap()
        .contains("limitations"));
    assert!(summary
        .glossary
        .iter()
        .any(|g| g.term.eq_ignore_ascii_case("lock-free")));
    assert!(summary
        .glossary
        .iter()
        .any(|g| g.term.eq_ignore_ascii_case("numa")));
}

#[tokio::test]
async fn test_summarize_endpoint_caches_in_sqlite_and_validates_inputs() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("sqlite memory");
    let repo = Arc::new(SqliteRepository::new(pool));
    repo.run_migrations().await.expect("migrations");

    let paper = sample_parallel_paper();
    repo.upsert_paper(&paper).await.unwrap();

    let extractor = Arc::new(CountingExtractor {
        calls: AtomicUsize::new(0),
    });
    let service = Arc::new(
        PaperService::new(
            Arc::new(StaticSource(paper)),
            repo.clone(),
            repo,
            extractor.clone(),
            Arc::new(StubPdf),
            Arc::new(PassthroughTranslator),
        )
        .with_summarizer(Arc::new(HybridSummarizer::new(None))),
    );
    let app = build_router(service);

    // 1. First call generates & persists summary in paper_summaries
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W7001/summarize?lang=es")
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
    assert_eq!(json["paperId"], "W7001");
    assert_eq!(json["language"], "es");
    assert!(json["objective"].as_str().unwrap().starts_with("[es]"));
    assert!(!json["glossary"].as_array().unwrap().is_empty());
    assert_eq!(extractor.calls.load(Ordering::SeqCst), 1);

    // 2. Second call hits SQLite cache -> extractor call count remains 1!
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W7001/summarize?lang=es")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(extractor.calls.load(Ordering::SeqCst), 1);

    // 3. Invalid paperId & invalid lang rejected with 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W7001:es/summarize?lang=es")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/papers/W7001/summarize?lang=evil")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
