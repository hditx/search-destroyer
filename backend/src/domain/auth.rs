use std::num::NonZeroU32;
use std::sync::Arc;

use axum::async_trait;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use ring::digest;
use ring::hmac;
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::domain::error::DomainError;

pub const DEFAULT_DEV_USER_ID: &str = "dev-local-user";
const PBKDF2_ITERATIONS: u32 = 100_000;
const ACCESS_TOKEN_TTL_SECS: i64 = 60 * 60; // 1 hour
const REFRESH_TOKEN_TTL_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    /// Strict JWT/Bearer authentication (always enforced in release builds).
    Jwt,
    /// Developer bypass mode: ONLY available in debug builds (`cfg(debug_assertions)`).
    #[cfg(debug_assertions)]
    Dev,
}

impl AuthMode {
    pub fn from_env() -> Self {
        #[cfg(debug_assertions)]
        {
            let raw = std::env::var("AUTH_MODE").unwrap_or_else(|_| "dev".to_string());
            if raw.eq_ignore_ascii_case("jwt") {
                AuthMode::Jwt
            } else {
                AuthMode::Dev
            }
        }
        #[cfg(not(debug_assertions))]
        {
            AuthMode::Jwt
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AuthMode::Jwt => "jwt",
            #[cfg(debug_assertions)]
            AuthMode::Dev => "dev",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub display_name: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_seconds: i64,
    pub user: PublicUser,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    pub id: String,
    pub email: String,
    pub display_name: String,
}

impl From<AuthUser> for PublicUser {
    fn from(u: AuthUser) -> Self {
        Self {
            id: u.id,
            email: u.email,
            display_name: u.display_name,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentUser {
    pub user_id: String,
    pub email: Option<String>,
    pub auth_mode: &'static str,
    pub is_dev_bypass: bool,
}

#[derive(Debug, Clone)]
pub struct RefreshTokenRecord {
    pub token_hash: String,
    pub user_id: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn create_user(&self, user: &AuthUser) -> Result<(), DomainError>;
    async fn find_user_by_email(&self, email: &str) -> Result<Option<AuthUser>, DomainError>;
    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<AuthUser>, DomainError>;
    async fn store_refresh_token(&self, record: &RefreshTokenRecord) -> Result<(), DomainError>;
    async fn find_refresh_token(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, DomainError>;
    async fn revoke_refresh_token(&self, token_hash: &str) -> Result<(), DomainError>;
}

#[derive(Debug, Serialize, Deserialize)]
struct JwtClaims {
    sub: String,
    email: String,
    iat: i64,
    exp: i64,
    typ: String,
}

/// Cryptographic JWT (HS256) + PBKDF2-HMAC-SHA256 password + refresh token service using `ring`.
#[derive(Clone)]
pub struct TokenService {
    secret: Vec<u8>,
    rng: SystemRandom,
}

impl TokenService {
    pub fn from_env() -> Result<Self, DomainError> {
        match std::env::var("JWT_SECRET") {
            Ok(secret) if secret.len() >= 32 => Ok(Self::new(secret.into_bytes())),
            Ok(_) => Err(DomainError::InvalidInput(
                "JWT_SECRET debe tener al menos 32 caracteres".to_string(),
            )),
            Err(_) => {
                #[cfg(debug_assertions)]
                {
                    // Deterministic-free ephemeral random secret per debug process start
                    let rng = SystemRandom::new();
                    let mut buf = [0u8; 32];
                    rng.fill(&mut buf).map_err(|_| {
                        DomainError::Storage("No se pudo generar secreto JWT temporal".to_string())
                    })?;
                    Ok(Self {
                        secret: buf.to_vec(),
                        rng,
                    })
                }
                #[cfg(not(debug_assertions))]
                {
                    Err(DomainError::InvalidInput(
                        "JWT_SECRET es obligatorio en compilaciones release".to_string(),
                    ))
                }
            }
        }
    }

    pub fn new(secret: Vec<u8>) -> Self {
        Self {
            secret,
            rng: SystemRandom::new(),
        }
    }

    pub fn hash_password(&self, password: &str) -> Result<String, DomainError> {
        let mut salt = [0u8; 16];
        self.rng
            .fill(&mut salt)
            .map_err(|_| DomainError::Storage("CSPRNG error".to_string()))?;

        let mut derived = [0u8; 32];
        let iters = NonZeroU32::new(PBKDF2_ITERATIONS).expect("non-zero");
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            iters,
            &salt,
            password.as_bytes(),
            &mut derived,
        );

        Ok(format!(
            "pbkdf2_sha256${PBKDF2_ITERATIONS}${}${}",
            hex::encode(salt),
            hex::encode(derived)
        ))
    }

    pub fn verify_password(&self, password: &str, stored: &str) -> bool {
        let parts: Vec<&str> = stored.split('$').collect();
        if parts.len() != 4 || parts[0] != "pbkdf2_sha256" {
            return false;
        }
        let Ok(iters_val) = parts[1].parse::<u32>() else {
            return false;
        };
        let Some(iters) = NonZeroU32::new(iters_val) else {
            return false;
        };
        let (Ok(salt), Ok(expected)) = (hex::decode(parts[2]), hex::decode(parts[3])) else {
            return false;
        };
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            iters,
            &salt,
            password.as_bytes(),
            &expected,
        )
        .is_ok()
    }

    pub fn issue_access_token(&self, user: &AuthUser) -> Result<(String, i64), DomainError> {
        let now = Utc::now().timestamp();
        let claims = JwtClaims {
            sub: user.id.clone(),
            email: user.email.clone(),
            iat: now,
            exp: now + ACCESS_TOKEN_TTL_SECS,
            typ: "access".to_string(),
        };

        let header_b64 = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload_json = serde_json::to_vec(&claims)
            .map_err(|e| DomainError::Storage(format!("JWT encode error: {e}")))?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);
        let signing_input = format!("{header_b64}.{payload_b64}");

        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.secret);
        let sig = hmac::sign(&key, signing_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(sig.as_ref());

        Ok((format!("{signing_input}.{sig_b64}"), ACCESS_TOKEN_TTL_SECS))
    }

    pub fn verify_access_token(&self, token: &str) -> Result<(String, String), DomainError> {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(DomainError::Unauthorized(
                "Token JWT con formato inválido".to_string(),
            ));
        }

        let signing_input = format!("{}.{}", parts[0], parts[1]);
        let sig = URL_SAFE_NO_PAD
            .decode(parts[2])
            .map_err(|_| DomainError::Unauthorized("Firma JWT inválida".to_string()))?;

        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.secret);
        hmac::verify(&key, signing_input.as_bytes(), &sig)
            .map_err(|_| DomainError::Unauthorized("Firma JWT no válida".to_string()))?;

        let payload_bytes = URL_SAFE_NO_PAD
            .decode(parts[1])
            .map_err(|_| DomainError::Unauthorized("Payload JWT inválido".to_string()))?;
        let claims: JwtClaims = serde_json::from_slice(&payload_bytes)
            .map_err(|_| DomainError::Unauthorized("Claims JWT inválidos".to_string()))?;

        if claims.typ != "access" {
            return Err(DomainError::Unauthorized(
                "Tipo de token inválido".to_string(),
            ));
        }
        if claims.exp <= Utc::now().timestamp() {
            return Err(DomainError::Unauthorized("Token JWT expirado".to_string()));
        }

        Ok((claims.sub, claims.email))
    }

    pub fn generate_opaque_refresh_token(
        &self,
    ) -> Result<(String, String, DateTime<Utc>), DomainError> {
        let mut raw = [0u8; 32];
        self.rng
            .fill(&mut raw)
            .map_err(|_| DomainError::Storage("CSPRNG error".to_string()))?;
        let plain = URL_SAFE_NO_PAD.encode(raw);
        let hash = Self::hash_token(&plain);
        let expires_at = Utc::now() + Duration::days(REFRESH_TOKEN_TTL_DAYS);
        Ok((plain, hash, expires_at))
    }

    pub fn hash_token(plain: &str) -> String {
        let d = digest::digest(&digest::SHA256, plain.as_bytes());
        hex::encode(d.as_ref())
    }

    pub fn generate_user_id(&self) -> Result<String, DomainError> {
        let mut raw = [0u8; 16];
        self.rng
            .fill(&mut raw)
            .map_err(|_| DomainError::Storage("CSPRNG error".to_string()))?;
        Ok(format!("usr_{}", hex::encode(raw)))
    }
}

#[derive(Serialize)]
struct AuthErrorBody {
    error: String,
}

pub struct AuthRejection {
    status: StatusCode,
    message: String,
}

impl IntoResponse for AuthRejection {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(AuthErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

/// Validates dev user IDs from `X-Dev-User` header (strict allowlist).
pub fn sanitize_dev_user_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return None;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !trimmed.contains("..")
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub trait HasAuthContext {
    fn auth_mode(&self) -> AuthMode;
    fn token_service(&self) -> &Arc<TokenService>;
}

#[async_trait]
impl<S> FromRequestParts<S> for CurrentUser
where
    S: HasAuthContext + Send + Sync,
{
    type Rejection = AuthRejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let mode = state.auth_mode();

        // 1. Always accept a valid Bearer JWT in BOTH Jwt and Dev modes
        if let Some(auth_val) = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
        {
            if let Some(token) = auth_val.strip_prefix("Bearer ").map(str::trim) {
                if token.is_empty() {
                    return Err(AuthRejection {
                        status: StatusCode::UNAUTHORIZED,
                        message: "Token Bearer vacío".to_string(),
                    });
                }
                match state.token_service().verify_access_token(token) {
                    Ok((user_id, email)) => {
                        return Ok(CurrentUser {
                            user_id,
                            email: Some(email),
                            auth_mode: mode.as_str(),
                            is_dev_bypass: false,
                        });
                    }
                    Err(err) => {
                        return Err(AuthRejection {
                            status: StatusCode::UNAUTHORIZED,
                            message: err.to_string(),
                        });
                    }
                }
            }
        }

        // 2. Developer bypass (strictly compiled ONLY in debug builds when AUTH_MODE=dev)
        #[cfg(debug_assertions)]
        if mode == AuthMode::Dev {
            let user_id = parts
                .headers
                .get("x-dev-user")
                .and_then(|h| h.to_str().ok())
                .and_then(sanitize_dev_user_id)
                .unwrap_or_else(|| DEFAULT_DEV_USER_ID.to_string());

            return Ok(CurrentUser {
                user_id,
                email: None,
                auth_mode: "dev",
                is_dev_bypass: true,
            });
        }

        Err(AuthRejection {
            status: StatusCode::UNAUTHORIZED,
            message: "Autenticación requerida (Authorization: Bearer <token>)".to_string(),
        })
    }
}
