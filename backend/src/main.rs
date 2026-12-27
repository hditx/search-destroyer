use std::net::SocketAddr;
use std::sync::Arc;

use sqlx::sqlite::SqlitePoolOptions;
use tracing_subscriber::EnvFilter;

use paperpulse_backend::adapters::extractor::html_extractor::HtmlReadabilityExtractor;
use paperpulse_backend::adapters::pdf_proxy::http_pdf::HttpPdfResolver;
use paperpulse_backend::adapters::persistence::sqlite_repo::SqliteRepository;
use paperpulse_backend::adapters::sources::aggregator::MultiSourceAggregator;
use paperpulse_backend::adapters::sources::arxiv::ArxivAdapter;
use paperpulse_backend::adapters::sources::core_api::CoreAdapter;
use paperpulse_backend::adapters::sources::doaj::DoajAdapter;
use paperpulse_backend::adapters::sources::europe_pmc::EuropePmcAdapter;
use paperpulse_backend::adapters::sources::openalex::OpenAlexAdapter;
use paperpulse_backend::adapters::sources::semantic_scholar::SemanticScholarAdapter;
use paperpulse_backend::adapters::translator::FreeHttpTranslator;
use paperpulse_backend::api::rate_limit::RateLimiter;
use paperpulse_backend::api::routes::build_router_with_notes;
use paperpulse_backend::domain::auth::{AuthMode, TokenService};
use paperpulse_backend::domain::ports::PaperSourcePort;
use paperpulse_backend::use_cases::auth_service::AuthService;
use paperpulse_backend::use_cases::collection_service::CollectionService;
use paperpulse_backend::use_cases::note_service::NoteService;
use paperpulse_backend::use_cases::paper_service::PaperService;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://paperpulse.db?mode=rwc".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    let sqlite_repo = Arc::new(SqliteRepository::new(pool));
    sqlite_repo.run_migrations().await?;

    let openalex_email = std::env::var("OPENALEX_EMAIL").ok();
    let openalex_api_key = std::env::var("OPENALEX_API_KEY").ok();
    let openalex = Arc::new(OpenAlexAdapter::new(openalex_email, openalex_api_key));

    let mut fallbacks: Vec<Arc<dyn PaperSourcePort>> = vec![
        Arc::new(DoajAdapter::new()),
        Arc::new(EuropePmcAdapter::new()),
        Arc::new(ArxivAdapter::new()),
    ];
    let mut active_sources = vec!["openalex", "doaj", "europepmc", "arxiv"];

    if let Ok(core_key) = std::env::var("CORE_API_KEY") {
        if !core_key.trim().is_empty() {
            fallbacks.push(Arc::new(CoreAdapter::new(core_key)));
            active_sources.push("core");
        }
    }
    if let Ok(s2_key) = std::env::var("SEMANTIC_SCHOLAR_API_KEY") {
        if !s2_key.trim().is_empty() {
            fallbacks.push(Arc::new(SemanticScholarAdapter::new(Some(s2_key))));
            active_sources.push("semantic_scholar");
        }
    }

    let source = Arc::new(MultiSourceAggregator::new(openalex, fallbacks));
    let extractor = Arc::new(HtmlReadabilityExtractor::new());
    let pdf_resolver = Arc::new(HttpPdfResolver::new());
    let translator = Arc::new(FreeHttpTranslator::new());

    let token_service = Arc::new(TokenService::from_env()?);
    let auth_service = Arc::new(AuthService::new(sqlite_repo.clone(), token_service.clone()));
    let collection_service = Arc::new(CollectionService::new(sqlite_repo.clone()));
    let note_service = Arc::new(NoteService::new(sqlite_repo.clone()));

    let service = Arc::new(PaperService::new(
        source,
        sqlite_repo.clone(),
        sqlite_repo,
        extractor,
        pdf_resolver,
        translator,
    ));

    let host = std::env::var("BIND_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let auth_mode = AuthMode::from_env();
    let app = build_router_with_notes(
        service,
        Some(auth_service),
        Some(collection_service),
        Some(note_service),
        token_service,
        auth_mode,
        RateLimiter::from_env(),
    );
    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    tracing::info!(
        "PaperPulse Rust backend listening on http://{addr} (AUTH_MODE={}, sources={:?})",
        auth_mode.as_str(),
        active_sources
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
