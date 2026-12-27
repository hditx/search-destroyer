use std::sync::Arc;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE,
    RANGE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::api::rate_limit::{rate_limit_middleware, RateLimiter};
use crate::domain::auth::{AuthMode, AuthResponse, CurrentUser, HasAuthContext, TokenService};
use crate::domain::error::DomainError;
use crate::domain::models::{
    InteractionKind, LibraryEntry, NoteKind, PaginatedPapers, PaperCollection, PaperContent,
    PaperFormat, PaperNote, PaperSummary, PdfPageIndex, ReadingStatus, RecommendationsResponse,
    SearchQuery, TopicAffinity,
};
use crate::use_cases::auth_service::AuthService;
use crate::use_cases::collection_service::CollectionService;
use crate::use_cases::note_service::{CreateNoteInput, NoteService};
use crate::use_cases::paper_service::PaperService;

#[derive(Clone)]
pub struct AppState {
    pub service: Arc<PaperService>,
    pub auth_service: Option<Arc<AuthService>>,
    pub collection_service: Option<Arc<CollectionService>>,
    pub note_service: Option<Arc<NoteService>>,
    pub token_service: Arc<TokenService>,
    pub auth_mode: AuthMode,
}

impl HasAuthContext for AppState {
    fn auth_mode(&self) -> AuthMode {
        self.auth_mode
    }

    fn token_service(&self) -> &Arc<TokenService> {
        &self.token_service
    }
}

pub fn build_router(service: Arc<PaperService>) -> Router {
    let token_service = Arc::new(
        TokenService::from_env().expect("JWT_SECRET válido requerido para iniciar el servidor"),
    );
    build_router_full(
        service,
        None,
        token_service,
        AuthMode::from_env(),
        RateLimiter::from_env(),
    )
}

pub fn build_router_with_auth_mode(service: Arc<PaperService>, auth_mode: AuthMode) -> Router {
    let token_service = Arc::new(TokenService::new(
        b"test-secret-key-at-least-32-bytes!!".to_vec(),
    ));
    build_router_full(
        service,
        None,
        token_service,
        auth_mode,
        RateLimiter::from_env(),
    )
}

pub fn build_router_with_config(
    service: Arc<PaperService>,
    auth_mode: AuthMode,
    rate_limiter: RateLimiter,
) -> Router {
    let token_service = Arc::new(TokenService::new(
        b"test-secret-key-at-least-32-bytes!!".to_vec(),
    ));
    build_router_full(service, None, token_service, auth_mode, rate_limiter)
}

pub fn build_router_full(
    service: Arc<PaperService>,
    auth_service: Option<Arc<AuthService>>,
    token_service: Arc<TokenService>,
    auth_mode: AuthMode,
    rate_limiter: RateLimiter,
) -> Router {
    build_router_all(
        service,
        auth_service,
        None,
        token_service,
        auth_mode,
        rate_limiter,
    )
}

pub fn build_router_all(
    service: Arc<PaperService>,
    auth_service: Option<Arc<AuthService>>,
    collection_service: Option<Arc<CollectionService>>,
    token_service: Arc<TokenService>,
    auth_mode: AuthMode,
    rate_limiter: RateLimiter,
) -> Router {
    build_router_with_notes(
        service,
        auth_service,
        collection_service,
        None,
        token_service,
        auth_mode,
        rate_limiter,
    )
}

pub fn build_router_with_notes(
    service: Arc<PaperService>,
    auth_service: Option<Arc<AuthService>>,
    collection_service: Option<Arc<CollectionService>>,
    note_service: Option<Arc<NoteService>>,
    token_service: Arc<TokenService>,
    auth_mode: AuthMode,
    rate_limiter: RateLimiter,
) -> Router {
    let state = AppState {
        service,
        auth_service,
        collection_service,
        note_service,
        token_service,
        auth_mode,
    };

    // Restrict CORS by default to local origins instead of wildcard '*' (Android native Ktor does not need CORS)
    let allowed_origins: Vec<HeaderValue> = std::env::var("CORS_ALLOWED_ORIGINS")
        .ok()
        .map(|raw| {
            raw.split(',')
                .filter_map(|s| HeaderValue::from_str(s.trim()).ok())
                .collect()
        })
        .filter(|v: &Vec<HeaderValue>| !v.is_empty())
        .unwrap_or_else(|| {
            vec![
                HeaderValue::from_static("http://localhost"),
                HeaderValue::from_static("http://127.0.0.1"),
            ]
        });

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            CONTENT_TYPE,
            RANGE,
            axum::http::header::AUTHORIZATION,
            axum::http::HeaderName::from_static("x-dev-user"),
        ]);

    Router::new()
        .route("/health", get(health))
        .route("/v1/auth/register", post(register_user))
        .route("/v1/auth/login", post(login_user))
        .route("/v1/auth/refresh", post(refresh_user_token))
        .route("/v1/auth/logout", post(logout_user))
        .route("/v1/auth/me", get(get_current_user))
        .route("/v1/papers/recent", get(get_recent_papers))
        .route("/v1/papers/search", get(search_papers))
        .route("/v1/papers/:paper_id/content", get(resolve_paper_content))
        .route(
            "/v1/papers/:paper_id/translate",
            post(translate_paper).get(translate_paper),
        )
        .route(
            "/v1/papers/:paper_id/summarize",
            post(summarize_paper).get(summarize_paper),
        )
        .route("/v1/papers/:paper_id/pdf", get(stream_paper_pdf))
        .route("/v1/papers/:paper_id/pages", get(get_pdf_page_index))
        .route(
            "/v1/papers/:paper_id/notes",
            get(list_paper_notes).post(create_paper_note),
        )
        .route(
            "/v1/papers/:paper_id/notes/:note_id",
            axum::routing::delete(delete_paper_note),
        )
        .route("/v1/recommendations", get(get_recommendations))
        .route("/v1/events/view", post(record_interaction))
        .route("/v1/events/dismiss", post(dismiss_recommendation))
        .route(
            "/v1/profile/topics",
            put(set_manual_interests).delete(reset_topic_profile),
        )
        .route("/v1/library", get(list_library))
        .route(
            "/v1/library/:paper_id",
            put(upsert_library_entry).delete(delete_library_entry),
        )
        .route(
            "/v1/collections",
            get(list_collections).post(create_collection),
        )
        .route(
            "/v1/collections/:collection_id",
            put(update_collection).delete(delete_collection),
        )
        .route(
            "/v1/collections/:collection_id/papers/:paper_id",
            put(add_paper_to_collection).delete(remove_paper_from_collection),
        )
        .route(
            "/v1/collections/:collection_id/export",
            get(export_collection),
        )
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn(move |req, next| {
            rate_limit_middleware(rate_limiter.clone(), req, next)
        }))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}

async fn security_headers_middleware(req: Request<Body>, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    if !headers.contains_key(CACHE_CONTROL) {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

struct ApiError(DomainError);

impl From<DomainError> for ApiError {
    fn from(value: DomainError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            DomainError::NotFound(_) => StatusCode::NOT_FOUND,
            DomainError::InvalidInput(_) => StatusCode::BAD_REQUEST,
            DomainError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            DomainError::Conflict(_) => StatusCode::CONFLICT,
            DomainError::UnsafeUrl(_) => StatusCode::FORBIDDEN,
            DomainError::ExternalSource(_) => StatusCode::BAD_GATEWAY,
            DomainError::Extraction(_) => StatusCode::UNPROCESSABLE_ENTITY,
            DomainError::Storage(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (
            status,
            Json(ErrorBody {
                error: self.0.to_string(),
            }),
        )
            .into_response()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    auth_mode: &'static str,
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "paperpulse-backend",
        auth_mode: state.auth_mode.as_str(),
    })
}

async fn get_current_user(user: CurrentUser) -> Json<CurrentUser> {
    Json(user)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterRequest {
    email: String,
    password: String,
    #[serde(default)]
    display_name: String,
}

async fn register_user(
    State(state): State<AppState>,
    Json(body): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), ApiError> {
    let auth = state.auth_service.as_ref().ok_or_else(|| {
        DomainError::Storage("Servicio de autenticación no inicializado".to_string())
    })?;
    let resp = auth
        .register(&body.email, &body.password, &body.display_name)
        .await?;
    Ok((StatusCode::CREATED, Json(resp)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginRequest {
    email: String,
    password: String,
}

async fn login_user(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    let auth = state.auth_service.as_ref().ok_or_else(|| {
        DomainError::Storage("Servicio de autenticación no inicializado".to_string())
    })?;
    let resp = auth.login(&body.email, &body.password).await?;
    Ok(Json(resp))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefreshRequest {
    refresh_token: String,
}

async fn refresh_user_token(
    State(state): State<AppState>,
    Json(body): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    let auth = state.auth_service.as_ref().ok_or_else(|| {
        DomainError::Storage("Servicio de autenticación no inicializado".to_string())
    })?;
    let resp = auth.refresh(&body.refresh_token).await?;
    Ok(Json(resp))
}

async fn logout_user(
    State(state): State<AppState>,
    Json(body): Json<RefreshRequest>,
) -> Result<StatusCode, ApiError> {
    let auth = state.auth_service.as_ref().ok_or_else(|| {
        DomainError::Storage("Servicio de autenticación no inicializado".to_string())
    })?;
    auth.logout(&body.refresh_token).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RecentParams {
    topic: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

async fn get_recent_papers(
    State(state): State<AppState>,
    Query(params): Query<RecentParams>,
) -> Result<Json<PaginatedPapers>, ApiError> {
    let page = state
        .service
        .get_recent_papers(
            params.topic.as_deref(),
            params.limit.unwrap_or(20),
            params.cursor.as_deref(),
        )
        .await?;
    Ok(Json(page))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchParams {
    q: String,
    topic: Option<String>,
    author: Option<String>,
    format: Option<String>,
    year_from: Option<i32>,
    limit: Option<usize>,
    cursor: Option<String>,
}

async fn search_papers(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<PaginatedPapers>, ApiError> {
    let format = match params.format.as_deref() {
        Some("pdf") => Some(PaperFormat::Pdf),
        Some("html") => Some(PaperFormat::Html),
        _ => None,
    };

    let page = state
        .service
        .search_papers(
            SearchQuery {
                query: params.q,
                topic: params.topic,
                author: params.author,
                format,
                year_from: params.year_from,
                limit: params.limit.unwrap_or(20),
                page: 1,
            },
            params.cursor.as_deref(),
        )
        .await?;

    Ok(Json(page))
}

#[derive(Deserialize)]
struct RecommendationsParams {
    limit: Option<usize>,
}

async fn get_recommendations(
    user: CurrentUser,
    State(state): State<AppState>,
    Query(params): Query<RecommendationsParams>,
) -> Result<Json<RecommendationsResponse>, ApiError> {
    let res = state
        .service
        .get_recommendations(&user.user_id, params.limit.unwrap_or(15))
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordInteractionRequest {
    paper_id: String,
    kind: InteractionKind,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TopicProfileResponse {
    topic_profile: Vec<TopicAffinity>,
}

async fn record_interaction(
    user: CurrentUser,
    State(state): State<AppState>,
    Json(body): Json<RecordInteractionRequest>,
) -> Result<Json<TopicProfileResponse>, ApiError> {
    let topic_profile = state
        .service
        .record_interaction(&user.user_id, &body.paper_id, body.kind)
        .await?;
    Ok(Json(TopicProfileResponse { topic_profile }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DismissRecommendationRequest {
    paper_id: Option<String>,
    topic: Option<String>,
    reason: Option<String>,
}

async fn dismiss_recommendation(
    user: CurrentUser,
    State(state): State<AppState>,
    Json(body): Json<DismissRecommendationRequest>,
) -> Result<Json<TopicProfileResponse>, ApiError> {
    let topic_profile = state
        .service
        .dismiss_recommendation(
            &user.user_id,
            body.paper_id.as_deref(),
            body.topic.as_deref(),
            body.reason.as_deref(),
        )
        .await?;
    Ok(Json(TopicProfileResponse { topic_profile }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetInterestsRequest {
    topics: Vec<String>,
}

async fn set_manual_interests(
    user: CurrentUser,
    State(state): State<AppState>,
    Json(body): Json<SetInterestsRequest>,
) -> Result<Json<TopicProfileResponse>, ApiError> {
    let topic_profile = state
        .service
        .set_manual_interests(&user.user_id, body.topics)
        .await?;
    Ok(Json(TopicProfileResponse { topic_profile }))
}

async fn reset_topic_profile(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<StatusCode, ApiError> {
    state.service.reset_topic_profile(&user.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct LibraryParams {
    status: Option<String>,
}

#[derive(Serialize)]
struct LibraryListResponse {
    items: Vec<LibraryEntry>,
}

async fn list_library(
    user: CurrentUser,
    State(state): State<AppState>,
    Query(params): Query<LibraryParams>,
) -> Result<Json<LibraryListResponse>, ApiError> {
    let status = match params.status.as_deref() {
        Some(raw) => Some(ReadingStatus::parse(raw).ok_or_else(|| {
            DomainError::InvalidInput(format!("Estado de biblioteca inválido: {raw}"))
        })?),
        None => None,
    };

    let items = state.service.list_library(&user.user_id, status).await?;
    Ok(Json(LibraryListResponse { items }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpsertLibraryRequest {
    status: ReadingStatus,
    progress_pct: Option<i32>,
    current_page: Option<i32>,
    total_pages: Option<i32>,
}

async fn upsert_library_entry(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    Json(body): Json<UpsertLibraryRequest>,
) -> Result<Json<LibraryEntry>, ApiError> {
    let entry = state
        .service
        .upsert_library_entry(
            &user.user_id,
            &paper_id,
            body.status,
            body.progress_pct,
            body.current_page,
            body.total_pages,
        )
        .await?;
    Ok(Json(entry))
}

async fn delete_library_entry(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state
        .service
        .delete_library_entry(&user.user_id, &paper_id)
        .await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(DomainError::NotFound(format!(
            "Paper '{paper_id}' no estaba en biblioteca"
        ))))
    }
}

#[derive(Serialize)]
struct CollectionListResponse {
    items: Vec<PaperCollection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateCollectionRequest {
    id: Option<String>,
    name: String,
    description: Option<String>,
    color_hex: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateCollectionRequest {
    name: String,
    description: Option<String>,
    color_hex: Option<String>,
}

fn require_collections(state: &AppState) -> Result<&Arc<CollectionService>, DomainError> {
    state
        .collection_service
        .as_ref()
        .ok_or_else(|| DomainError::Storage("Servicio de colecciones no inicializado".to_string()))
}

async fn list_collections(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<Json<CollectionListResponse>, ApiError> {
    let cols = require_collections(&state)?
        .list_collections(&user.user_id)
        .await?;
    Ok(Json(CollectionListResponse { items: cols }))
}

async fn create_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Json(body): Json<CreateCollectionRequest>,
) -> Result<(StatusCode, Json<PaperCollection>), ApiError> {
    let col = require_collections(&state)?
        .create_collection(
            &user.user_id,
            body.id.as_deref(),
            &body.name,
            body.description.as_deref(),
            body.color_hex.as_deref(),
        )
        .await?;
    Ok((StatusCode::CREATED, Json(col)))
}

async fn update_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(collection_id): Path<String>,
    Json(body): Json<UpdateCollectionRequest>,
) -> Result<Json<PaperCollection>, ApiError> {
    let col = require_collections(&state)?
        .update_collection(
            &user.user_id,
            &collection_id,
            &body.name,
            body.description.as_deref(),
            body.color_hex.as_deref(),
        )
        .await?;
    Ok(Json(col))
}

async fn delete_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(collection_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_collections(&state)?
        .delete_collection(&user.user_id, &collection_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_paper_to_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Path((collection_id, paper_id)): Path<(String, String)>,
) -> Result<Json<PaperCollection>, ApiError> {
    let col = require_collections(&state)?
        .add_paper_to_collection(&user.user_id, &collection_id, &paper_id)
        .await?;
    Ok(Json(col))
}

async fn remove_paper_from_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Path((collection_id, paper_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    require_collections(&state)?
        .remove_paper_from_collection(&user.user_id, &collection_id, &paper_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ExportCollectionParams {
    format: Option<String>,
}

async fn export_collection(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(collection_id): Path<String>,
    Query(params): Query<ExportCollectionParams>,
) -> Result<Response, ApiError> {
    let raw_format = params.format.as_deref().unwrap_or("bibtex");
    let (filename, content_type, body) = require_collections(&state)?
        .export_collection(&user.user_id, &collection_id, raw_format)
        .await?;

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, content_type);
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        builder = builder.header(CONTENT_DISPOSITION, cd);
    }
    builder
        .body(Body::from(body))
        .map_err(|e| ApiError(DomainError::Storage(e.to_string())))
}

#[derive(Serialize)]
struct PaperNoteListResponse {
    items: Vec<PaperNote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePaperNoteRequest {
    id: Option<String>,
    kind: NoteKind,
    page_number: Option<i32>,
    section_heading: Option<String>,
    quote_text: Option<String>,
    body: Option<String>,
    color_hex: Option<String>,
}

fn require_notes(state: &AppState) -> Result<&Arc<NoteService>, DomainError> {
    state
        .note_service
        .as_ref()
        .ok_or_else(|| DomainError::Storage("Servicio de notas no inicializado".to_string()))
}

async fn list_paper_notes(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
) -> Result<Json<PaperNoteListResponse>, ApiError> {
    let items = require_notes(&state)?
        .list_notes(&user.user_id, &paper_id)
        .await?;
    Ok(Json(PaperNoteListResponse { items }))
}

async fn create_paper_note(
    user: CurrentUser,
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    Json(body): Json<CreatePaperNoteRequest>,
) -> Result<(StatusCode, Json<PaperNote>), ApiError> {
    let created = require_notes(&state)?
        .create_note(
            &user.user_id,
            &paper_id,
            CreateNoteInput {
                id: body.id,
                kind: body.kind,
                page_number: body.page_number,
                section_heading: body.section_heading,
                quote_text: body.quote_text,
                body: body.body,
                color_hex: body.color_hex,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn delete_paper_note(
    user: CurrentUser,
    State(state): State<AppState>,
    Path((paper_id, note_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    require_notes(&state)?
        .delete_note(&user.user_id, &paper_id, &note_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContentParams {
    force_extract: Option<bool>,
}

async fn resolve_paper_content(
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    Query(params): Query<ContentParams>,
) -> Result<Json<PaperContent>, ApiError> {
    let content = state
        .service
        .resolve_paper_content(&paper_id, params.force_extract.unwrap_or(false))
        .await?;
    Ok(Json(content))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TranslateParams {
    target: Option<String>,
}

async fn translate_paper(
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    Query(params): Query<TranslateParams>,
) -> Result<Json<PaperContent>, ApiError> {
    let target = params.target.as_deref().unwrap_or("es");
    let content = state.service.translate_paper(&paper_id, target).await?;
    Ok(Json(content))
}

#[derive(Deserialize)]
struct SummarizeParams {
    lang: Option<String>,
}

async fn summarize_paper(
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    Query(params): Query<SummarizeParams>,
) -> Result<Json<PaperSummary>, ApiError> {
    let lang = params.lang.as_deref().unwrap_or("es");
    let summary = state.service.summarize_paper(&paper_id, lang).await?;
    Ok(Json(summary))
}

async fn stream_paper_pdf(
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let range_header = headers.get(RANGE).and_then(|v| v.to_str().ok());
    let pdf_resp = state
        .service
        .stream_paper_pdf(&paper_id, range_header)
        .await?;

    let status = StatusCode::from_u16(pdf_resp.status_code).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder().status(status);

    if let Ok(ct) = HeaderValue::from_str(&pdf_resp.content_type) {
        builder = builder.header(CONTENT_TYPE, ct);
    }
    if let Some(len) = pdf_resp.content_length {
        builder = builder.header(CONTENT_LENGTH, len.to_string());
    }
    if let Some(ref cr) = pdf_resp.content_range {
        if let Ok(v) = HeaderValue::from_str(cr) {
            builder = builder.header(CONTENT_RANGE, v);
        }
    }
    if let Some(ref ar) = pdf_resp.accept_ranges {
        if let Ok(v) = HeaderValue::from_str(ar) {
            builder = builder.header(ACCEPT_RANGES, v);
        }
    }

    let body = Body::from_stream(pdf_resp.stream);
    builder
        .body(body)
        .map_err(|e| ApiError(DomainError::ExternalSource(e.to_string())))
}

async fn get_pdf_page_index(
    State(state): State<AppState>,
    Path(paper_id): Path<String>,
) -> Result<Json<PdfPageIndex>, ApiError> {
    let idx = state.service.get_pdf_page_index(&paper_id).await?;
    Ok(Json(idx))
}
