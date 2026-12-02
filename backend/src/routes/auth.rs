use axum::{extract::State, Json};

use crate::{
    auth::AuthUser,
    db::users,
    dto::{LoginRequest, LoginResponse, TokenResponse, UserDto, Verify2faRequest},
    error::{AppError, AppResult, ErrorBody},
    extract::ApiJson,
    services,
    state::AppState,
};

/// Step 1 of login: checks email + password, emails a 6-digit code and returns a
/// `login_challenge_id`. Does not return a token.
#[utoipa::path(
    post, path = "/auth/login", tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Challenge created, code emailed", body = LoginResponse),
        (status = 401, description = "Wrong email or password", body = ErrorBody),
        (status = 422, description = "Malformed input", body = ErrorBody),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    Ok(Json(services::auth::login(&state, req).await?))
}

/// Step 2 of login: exchanges a valid, unexpired, unused code for a JWT.
#[utoipa::path(
    post, path = "/auth/verify-2fa", tag = "auth",
    request_body = Verify2faRequest,
    responses(
        (status = 200, description = "Verified; JWT issued", body = TokenResponse),
        (status = 401, description = "invalid_code, challenge_expired, challenge_used or too_many_attempts", body = ErrorBody),
        (status = 404, description = "Unknown challenge", body = ErrorBody),
        (status = 422, description = "Code is not 6 digits", body = ErrorBody),
    )
)]
pub async fn verify_2fa(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<Verify2faRequest>,
) -> AppResult<Json<TokenResponse>> {
    Ok(Json(services::auth::verify_2fa(&state, req).await?))
}

/// The authenticated user.
#[utoipa::path(
    get, path = "/auth/me", tag = "auth",
    security(("bearer" = [])),
    responses(
        (status = 200, body = UserDto),
        (status = 401, body = ErrorBody),
    )
)]
pub async fn me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<UserDto>> {
    let user = users::find_by_id(&state.db, user.id)
        .await?
        .ok_or(AppError::Unauthorized)?;
    Ok(Json(user.into()))
}
