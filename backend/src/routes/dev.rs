//! Development-only routes, mounted when `DEV_ROUTES=true`.

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};

use crate::{
    db::email_logs,
    dto::{EmailLogDto, EmailLogQuery, SeedResponse, StatusResponse},
    error::{AppError, AppResult, ErrorBody},
    extract::ApiQuery,
    services::{self, validate},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/seed/users", post(seed_users))
        .route("/dev/reset", post(reset))
        .route("/dev/email-logs/latest", get(latest_email))
}

/// Creates the Admin and James Bond users (idempotent).
#[utoipa::path(post, path = "/seed/users", tag = "dev", responses((status = 200, body = SeedResponse)))]
pub async fn seed_users(State(state): State<AppState>) -> AppResult<Json<SeedResponse>> {
    let users = services::seed::seed_users(&state).await?;
    Ok(Json(SeedResponse { users }))
}

/// Deletes all tasks, login challenges and emails, and flushes cached task lists.
#[utoipa::path(post, path = "/dev/reset", tag = "dev", responses((status = 200, body = StatusResponse)))]
pub async fn reset(State(state): State<AppState>) -> AppResult<Json<StatusResponse>> {
    services::seed::reset(&state).await?;
    Ok(Json(StatusResponse {
        status: "reset".into(),
    }))
}

/// The latest email in the development outbox, including the parsed verification code.
#[utoipa::path(
    get, path = "/dev/email-logs/latest", tag = "dev",
    params(EmailLogQuery),
    responses(
        (status = 200, body = EmailLogDto),
        (status = 404, description = "No email sent yet", body = ErrorBody),
    )
)]
pub async fn latest_email(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<EmailLogQuery>,
) -> AppResult<Json<EmailLogDto>> {
    let recipient = query.email.as_deref().map(validate::email).transpose()?;
    let log = email_logs::latest(&state.db, recipient.as_deref())
        .await?
        .ok_or_else(|| AppError::NotFound("No emails have been sent yet".into()))?;
    Ok(Json(log.into()))
}
