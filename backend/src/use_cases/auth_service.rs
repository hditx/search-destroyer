use std::sync::Arc;

use chrono::Utc;

use crate::domain::auth::{
    AuthResponse, AuthUser, PublicUser, RefreshTokenRecord, TokenService, UserRepository,
};
use crate::domain::error::DomainError;

pub struct AuthService {
    user_repo: Arc<dyn UserRepository>,
    tokens: Arc<TokenService>,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepository>, tokens: Arc<TokenService>) -> Self {
        Self { user_repo, tokens }
    }

    pub async fn register(
        &self,
        email: &str,
        password: &str,
        display_name: &str,
    ) -> Result<AuthResponse, DomainError> {
        let normalized_email = validate_and_normalize_email(email)?;
        validate_password(password)?;
        let clean_name = sanitize_display_name(display_name, &normalized_email)?;

        if self
            .user_repo
            .find_user_by_email(&normalized_email)
            .await?
            .is_some()
        {
            return Err(DomainError::Conflict(
                "Ya existe una cuenta registrada con ese correo".to_string(),
            ));
        }

        let user = AuthUser {
            id: self.tokens.generate_user_id()?,
            email: normalized_email,
            display_name: clean_name,
            password_hash: self.tokens.hash_password(password)?,
            created_at: Utc::now(),
        };

        self.user_repo.create_user(&user).await?;
        self.issue_session(user).await
    }

    pub async fn login(&self, email: &str, password: &str) -> Result<AuthResponse, DomainError> {
        let normalized_email = validate_and_normalize_email(email)?;
        if password.is_empty() || password.len() > 128 {
            return Err(DomainError::Unauthorized(
                "Credenciales inválidas".to_string(),
            ));
        }

        let Some(user) = self.user_repo.find_user_by_email(&normalized_email).await? else {
            return Err(DomainError::Unauthorized(
                "Credenciales inválidas".to_string(),
            ));
        };

        if !self.tokens.verify_password(password, &user.password_hash) {
            return Err(DomainError::Unauthorized(
                "Credenciales inválidas".to_string(),
            ));
        }

        self.issue_session(user).await
    }

    pub async fn refresh(&self, plain_refresh_token: &str) -> Result<AuthResponse, DomainError> {
        let trimmed = plain_refresh_token.trim();
        if trimmed.is_empty() || trimmed.len() > 256 {
            return Err(DomainError::Unauthorized(
                "Refresh token inválido".to_string(),
            ));
        }

        let token_hash = TokenService::hash_token(trimmed);
        let Some(record) = self.user_repo.find_refresh_token(&token_hash).await? else {
            return Err(DomainError::Unauthorized(
                "Refresh token no reconocido".to_string(),
            ));
        };

        if record.revoked_at.is_some() || record.expires_at <= Utc::now() {
            return Err(DomainError::Unauthorized(
                "Refresh token expirado o revocado".to_string(),
            ));
        }

        // Rotate refresh token on every use
        self.user_repo.revoke_refresh_token(&token_hash).await?;

        let Some(user) = self.user_repo.find_user_by_id(&record.user_id).await? else {
            return Err(DomainError::Unauthorized(
                "Usuario asociado no encontrado".to_string(),
            ));
        };

        self.issue_session(user).await
    }

    pub async fn logout(&self, plain_refresh_token: &str) -> Result<(), DomainError> {
        let trimmed = plain_refresh_token.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let token_hash = TokenService::hash_token(trimmed);
        self.user_repo.revoke_refresh_token(&token_hash).await
    }

    async fn issue_session(&self, user: AuthUser) -> Result<AuthResponse, DomainError> {
        let (access_token, expires_in_seconds) = self.tokens.issue_access_token(&user)?;
        let (refresh_plain, refresh_hash, expires_at) =
            self.tokens.generate_opaque_refresh_token()?;

        self.user_repo
            .store_refresh_token(&RefreshTokenRecord {
                token_hash: refresh_hash,
                user_id: user.id.clone(),
                expires_at,
                revoked_at: None,
            })
            .await?;

        Ok(AuthResponse {
            access_token,
            refresh_token: refresh_plain,
            expires_in_seconds,
            user: PublicUser::from(user),
        })
    }
}

fn validate_and_normalize_email(raw: &str) -> Result<String, DomainError> {
    let email = raw.trim().to_lowercase();
    if email.len() < 5 || email.len() > 160 || email.chars().any(char::is_whitespace) {
        return Err(DomainError::InvalidInput(
            "Correo electrónico inválido".to_string(),
        ));
    }
    let Some((local, domain)) = email.split_once('@') else {
        return Err(DomainError::InvalidInput(
            "Correo electrónico inválido".to_string(),
        ));
    };
    if local.is_empty() || domain.len() < 3 || !domain.contains('.') || domain.contains('@') {
        return Err(DomainError::InvalidInput(
            "Correo electrónico inválido".to_string(),
        ));
    }
    Ok(email)
}

fn validate_password(password: &str) -> Result<(), DomainError> {
    if password.len() < 8 || password.len() > 128 {
        return Err(DomainError::InvalidInput(
            "La contraseña debe tener entre 8 y 128 caracteres".to_string(),
        ));
    }
    Ok(())
}

fn sanitize_display_name(raw: &str, fallback_email: &str) -> Result<String, DomainError> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(64)
        .collect();
    if cleaned.is_empty() {
        let prefix = fallback_email
            .split('@')
            .next()
            .unwrap_or("Investigador")
            .chars()
            .take(32)
            .collect();
        Ok(prefix)
    } else {
        Ok(cleaned)
    }
}
