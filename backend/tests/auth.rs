//! Auth endpoints: seed, login, verify-2fa, me.

mod common;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn seed_creates_two_users_then_is_idempotent(pool: PgPool) {
    let app = TestApp::new(pool);
    let first = app.seed().await;
    let users = first.body["users"].as_array().unwrap();
    assert_eq!(users.len(), 2);
    assert!(users.iter().all(|u| u["created"] == true));
    let second = app.seed().await;
    assert!(second.body["users"]
        .as_array()
        .unwrap()
        .iter()
        .all(|u| u["created"] == false));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(app.db())
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test]
async fn seed_stores_argon2id_hash_not_plaintext(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    for (email, plain) in [(ADMIN_EMAIL, ADMIN_PASSWORD), (BOND_EMAIL, BOND_PASSWORD)] {
        let hash: String = sqlx::query_scalar("SELECT hashed_password FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(app.db())
            .await
            .unwrap();
        assert!(hash.starts_with("$argon2id$"), "hash was {hash}");
        assert_ne!(hash, plain);
        assert!(!hash.contains(plain));
    }
}

#[sqlx::test]
async fn login_returns_challenge_without_token(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let res = app
        .post(
            "/auth/login",
            None,
            json!({ "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD }),
        )
        .await;
    res.assert_status(StatusCode::OK);
    assert!(res.body["login_challenge_id"].as_str().is_some());
    assert!(res.body.get("access_token").is_none());
}

#[sqlx::test]
async fn login_stores_hashed_code_only(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    let hash: String = sqlx::query_scalar("SELECT code_hash FROM login_challenges WHERE id = $1")
        .bind(id)
        .fetch_one(app.db())
        .await
        .unwrap();
    assert!(!hash.is_empty());
    assert!(!hash.contains(&code));
}

#[sqlx::test]
async fn login_wrong_password_and_unknown_email_are_401(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    app.post(
        "/auth/login",
        None,
        json!({ "email": ADMIN_EMAIL, "password": "nope" }),
    )
    .await
    .assert_error(StatusCode::UNAUTHORIZED, "invalid_credentials");
    app.post(
        "/auth/login",
        None,
        json!({ "email": "ghost@example.com", "password": ADMIN_PASSWORD }),
    )
    .await
    .assert_error(StatusCode::UNAUTHORIZED, "invalid_credentials");
}

#[sqlx::test]
async fn login_malformed_email_is_422(pool: PgPool) {
    let app = TestApp::new(pool);
    app.post(
        "/auth/login",
        None,
        json!({ "email": "not-an-email", "password": "x" }),
    )
    .await
    .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
}

#[sqlx::test]
async fn login_non_json_body_is_400(pool: PgPool) {
    let app = TestApp::new(pool);
    let req = Request::builder()
        .method("POST")
        .uri("/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("this is not json"))
        .unwrap();
    app.send(req)
        .await
        .assert_error(StatusCode::BAD_REQUEST, "bad_request");
}

#[sqlx::test]
async fn verify_correct_code_returns_bearer_token_and_role(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    for (email, password, role) in [
        (ADMIN_EMAIL, ADMIN_PASSWORD, "admin"),
        (BOND_EMAIL, BOND_PASSWORD, "staff"),
    ] {
        let id = app.start_login(email, password).await;
        let code = app.latest_code(email).await;
        let res = app.verify(id, &code).await;
        res.assert_status(StatusCode::OK);
        assert_eq!(res.body["token_type"], "Bearer");
        assert!(!res.body["access_token"].as_str().unwrap().is_empty());
        assert_eq!(res.body["user"]["role"], role);
        assert_eq!(res.body["user"]["email"], email);
    }
}

#[sqlx::test]
async fn verify_wrong_code_is_invalid_code(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    app.verify(id, wrong)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "invalid_code");
}

#[sqlx::test]
async fn verify_reused_code_is_challenge_used(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    app.verify(id, &code).await.assert_status(StatusCode::OK);
    app.verify(id, &code)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "challenge_used");
}

#[sqlx::test]
async fn verify_expired_challenge(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    app.expire_challenge(id).await;
    app.verify(id, &code)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "challenge_expired");
}

#[sqlx::test]
async fn verify_locks_after_five_wrong_codes(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        app.verify(id, wrong)
            .await
            .assert_error(StatusCode::UNAUTHORIZED, "invalid_code");
    }
    app.verify(id, &code)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "too_many_attempts");
}

#[sqlx::test]
async fn verify_unknown_challenge_is_404(pool: PgPool) {
    let app = TestApp::new(pool);
    app.verify(Uuid::new_v4(), "123456")
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn verify_non_six_digit_code_is_422(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let id = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    for bad in ["12345", "1234567", "abcdef", ""] {
        app.verify(id, bad)
            .await
            .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
    }
}

#[sqlx::test]
async fn code_from_one_challenge_fails_on_another(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let first = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let first_code = app.latest_code(ADMIN_EMAIL).await;
    let second = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let second_code = app.latest_code(ADMIN_EMAIL).await;
    if first_code != second_code {
        app.verify(second, &first_code)
            .await
            .assert_error(StatusCode::UNAUTHORIZED, "invalid_code");
    }
    app.verify(second, &second_code)
        .await
        .assert_status(StatusCode::OK);
    // The first challenge is still independently usable with its own code.
    app.verify(first, &first_code)
        .await
        .assert_status(StatusCode::OK);
}

#[sqlx::test]
async fn me_returns_user_with_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let res = app.get("/auth/me", Some(&admin)).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["email"], ADMIN_EMAIL);
    assert_eq!(res.body["role"], "admin");
    let res = app.get("/auth/me", Some(&bond)).await;
    assert_eq!(res.body["email"], BOND_EMAIL);
    assert_eq!(res.body["role"], "staff");
}

#[sqlx::test]
async fn me_rejects_missing_garbage_and_tampered_tokens(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, bond) = app.tokens().await;
    app.get("/auth/me", None)
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "unauthorized");
    app.get("/auth/me", Some("garbage"))
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "unauthorized");

    let mut parts: Vec<String> = bond.split('.').map(str::to_owned).collect();
    let mut payload: Vec<char> = parts[1].chars().collect();
    let mid = payload.len() / 2;
    payload[mid] = if payload[mid] == 'A' { 'B' } else { 'A' };
    parts[1] = payload.into_iter().collect();
    let tampered = parts.join(".");
    assert_ne!(tampered, bond);
    app.get("/auth/me", Some(&tampered))
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "unauthorized");
}
