use std::sync::Arc;

use axum::{extract::FromRequestParts, http::request::Parts};
use uuid::Uuid;

use crate::{auth::jwt, error::AppError, logging::RequestContext, models::Role, state::AppState};

/// The caller, resolved from a valid `Authorization: Bearer <jwt>` header.
///
/// Identity and role come from the signed token, so authorization checks need no
/// database round trip (which also keeps cached reads database-free). A role change
/// therefore takes effect when the user's current token expires.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
    pub role: Role,
}

impl AuthUser {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }

    /// `403 Forbidden` with `message` unless the caller is an admin.
    pub fn require_admin(&self, message: &str) -> Result<(), AppError> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden(message.to_owned()))
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or(AppError::Unauthorized)?;

        let claims = jwt::verify(&state.config, token)?;

        if let Some(ctx) = parts.extensions.get::<Arc<RequestContext>>() {
            ctx.set_user(&claims.email);
        }

        Ok(Self {
            id: claims.sub,
            email: claims.email,
            role: claims.role,
        })
    }
}
