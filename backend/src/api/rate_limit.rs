use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderValue, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use tokio::sync::Mutex;

const MAX_TRACKED_CLIENTS: usize = 4096;

#[derive(Clone)]
pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    trust_proxy: bool,
    buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration, trust_proxy: bool) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window,
            trust_proxy,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn from_env() -> Self {
        let max_per_min = std::env::var("RATE_LIMIT_PER_MINUTE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(120);
        let trust_proxy = std::env::var("TRUST_PROXY")
            .ok()
            .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        Self::new(max_per_min, Duration::from_secs(60), trust_proxy)
    }

    pub async fn check(&self, client_key: &str) -> RateLimitDecision {
        let now = Instant::now();
        let cutoff = now.checked_sub(self.window).unwrap_or(now);
        let mut guard = self.buckets.lock().await;

        if guard.len() >= MAX_TRACKED_CLIENTS && !guard.contains_key(client_key) {
            guard.retain(|_, q| q.back().is_some_and(|&t| t > cutoff));
        }

        let queue = guard.entry(client_key.to_string()).or_default();
        while queue.front().is_some_and(|&t| t <= cutoff) {
            queue.pop_front();
        }

        if queue.len() >= self.max_requests {
            let retry_after = queue
                .front()
                .map(|&oldest| {
                    self.window
                        .saturating_sub(now.saturating_duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return RateLimitDecision {
                allowed: false,
                limit: self.max_requests,
                remaining: 0,
                retry_after_secs: retry_after,
            };
        }

        queue.push_back(now);
        let remaining = self.max_requests.saturating_sub(queue.len());
        RateLimitDecision {
            allowed: true,
            limit: self.max_requests,
            remaining,
            retry_after_secs: 0,
        }
    }

    fn extract_client_key(&self, req: &Request<Body>) -> String {
        if self.trust_proxy {
            if let Some(xff) = req
                .headers()
                .get("x-forwarded-for")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.split(',').next())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return xff.to_string();
            }
        }
        req.extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip().to_string())
            .unwrap_or_else(|| "local".to_string())
    }
}

pub struct RateLimitDecision {
    pub allowed: bool,
    pub limit: usize,
    pub remaining: usize,
    pub retry_after_secs: u64,
}

#[derive(Serialize)]
struct RateLimitErrorBody {
    error: String,
    retry_after_seconds: u64,
}

pub async fn rate_limit_middleware(
    limiter: RateLimiter,
    req: Request<Body>,
    next: Next,
) -> Response {
    if req.uri().path() == "/health" {
        return next.run(req).await;
    }

    let key = limiter.extract_client_key(&req);
    let decision = limiter.check(&key).await;

    if !decision.allowed {
        let mut resp = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(RateLimitErrorBody {
                error: "Demasiadas solicitudes. Intenta nuevamente en unos segundos.".to_string(),
                retry_after_seconds: decision.retry_after_secs,
            }),
        )
            .into_response();
        let headers = resp.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&decision.retry_after_secs.to_string()) {
            headers.insert("retry-after", v);
        }
        if let Ok(v) = HeaderValue::from_str(&decision.limit.to_string()) {
            headers.insert("x-ratelimit-limit", v);
        }
        headers.insert("x-ratelimit-remaining", HeaderValue::from_static("0"));
        return resp;
    }

    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&decision.limit.to_string()) {
        headers.insert("x-ratelimit-limit", v);
    }
    if let Ok(v) = HeaderValue::from_str(&decision.remaining.to_string()) {
        headers.insert("x-ratelimit-remaining", v);
    }
    resp
}
