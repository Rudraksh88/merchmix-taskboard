//! Two-step login: password check -> emailed one-time code -> JWT.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::{
    auth::{jwt, otp, password},
    db::{challenges, users},
    dto::{LoginRequest, LoginResponse, TokenResponse, Verify2faRequest},
    error::{AppError, AppResult},
    models::LoginChallenge,
    services::validate,
    state::AppState,
};

/// Step 1: verify the password, then create a challenge and email its code.
/// Never returns a token.
pub async fn login(state: &AppState, req: LoginRequest) -> AppResult<LoginResponse> {
    let email = validate::email(&req.email)?;
    if req.password.is_empty() {
        return Err(AppError::Validation("password must not be empty".into()));
    }

    let user = users::find_by_email(&state.db, &email).await?;
    let stored_hash = user.as_ref().map(|u| u.hashed_password.clone());
    // Runs even for unknown emails so response timing does not reveal which emails exist.
    let password_ok = password::verify_password(req.password, stored_hash).await?;
    let user = match user {
        Some(user) if password_ok => user,
        _ => return Err(AppError::InvalidCredentials),
    };

    let challenge_id = Uuid::new_v4();
    let code = otp::generate_code();
    let code_hash = otp::hash_code(&state.config.otp_secret, challenge_id, &code);
    let ttl = state.config.otp_ttl;
    let expires_at = Utc::now() + Duration::seconds(ttl.as_secs() as i64);

    let mut tx = state.db.begin().await?;
    challenges::insert(&mut tx, challenge_id, user.id, &code_hash, expires_at).await?;
    let mail = state
        .mailer
        .queue_login_code(
            &mut tx,
            &user,
            &code,
            expires_at,
            ttl.as_secs().div_ceil(60),
        )
        .await?;
    tx.commit().await?;
    state.mailer.deliver(&mail);

    Ok(LoginResponse {
        login_challenge_id: challenge_id,
        expires_at,
        message: format!(
            "Verification code sent to {}",
            validate::mask_email(&user.email)
        ),
    })
}

/// Step 2: check the code and, only then, issue a JWT.
pub async fn verify_2fa(state: &AppState, req: Verify2faRequest) -> AppResult<TokenResponse> {
    let code = req.code.trim();
    if !otp::is_well_formed(code) {
        return Err(AppError::Validation(format!(
            "code must be exactly {} digits",
            otp::CODE_LEN
        )));
    }

    let id = req.login_challenge_id;
    let challenge = challenges::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Login challenge not found".into()))?;
    let max_attempts = state.config.otp_max_attempts;
    reject_unusable(&challenge, max_attempts)?;

    // Count the attempt before checking the code so concurrent guesses share the budget.
    if !challenges::reserve_attempt(&state.db, id, max_attempts).await? {
        let latest = challenges::find(&state.db, id).await?.unwrap_or(challenge);
        reject_unusable(&latest, max_attempts)?;
        return Err(AppError::TooManyAttempts);
    }

    if !otp::verify_code(&state.config.otp_secret, id, code, &challenge.code_hash) {
        return Err(AppError::InvalidCode);
    }

    // Single-use: only one concurrent request can flip `consumed_at`.
    let user_id = match challenges::consume(&state.db, id, Utc::now()).await? {
        Some(user_id) => user_id,
        None if challenge.expires_at <= Utc::now() => return Err(AppError::ChallengeExpired),
        None => return Err(AppError::ChallengeUsed),
    };

    let user = users::find_by_id(&state.db, user_id)
        .await?
        .ok_or(AppError::Unauthorized)?;
    let (access_token, expires_in) = jwt::issue(&state.config, &user)?;
    Ok(TokenResponse {
        access_token,
        token_type: "Bearer".into(),
        expires_in,
        user: user.into(),
    })
}

fn reject_unusable(challenge: &LoginChallenge, max_attempts: i32) -> AppResult<()> {
    if challenge.consumed_at.is_some() {
        Err(AppError::ChallengeUsed)
    } else if challenge.expires_at <= Utc::now() {
        Err(AppError::ChallengeExpired)
    } else if challenge.attempts >= max_attempts {
        Err(AppError::TooManyAttempts)
    } else {
        Ok(())
    }
}
