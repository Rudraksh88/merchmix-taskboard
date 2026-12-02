//! Health, routing, dev routes, OpenAPI, request ids.

mod common;

use axum::http::StatusCode;
use common::*;
use sqlx::PgPool;

#[sqlx::test]
async fn health_ok(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.get("/health", None).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["status"], "ok");
}

#[sqlx::test]
async fn unknown_route_is_json_404(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.get("/nope", None).await;
    res.assert_error(StatusCode::NOT_FOUND, "not_found");
    assert!(res.body["error"]["message"].is_string());
}

#[sqlx::test]
async fn dev_routes_hidden_when_disabled(pool: PgPool) {
    let app = TestApp::with_config(pool, |c| c.dev_routes = false);
    app.request("POST", "/seed/users", None, None)
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
    app.get("/dev/email-logs/latest", None)
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn email_log_404_when_empty(pool: PgPool) {
    let app = TestApp::new(pool);
    app.get("/dev/email-logs/latest", None)
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn email_log_filters_by_recipient(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    app.start_login(BOND_EMAIL, BOND_PASSWORD).await;
    let bond = app
        .get(&format!("/dev/email-logs/latest?email={BOND_EMAIL}"), None)
        .await;
    bond.assert_status(StatusCode::OK);
    assert_eq!(bond.body["to"], BOND_EMAIL);
    assert_eq!(bond.body["code"].as_str().unwrap().len(), 6);
    let admin = app
        .get(&format!("/dev/email-logs/latest?email={ADMIN_EMAIL}"), None)
        .await;
    assert_eq!(admin.body["to"], ADMIN_EMAIL);
}

#[sqlx::test]
async fn openapi_lists_view_my_tasks(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.get("/openapi.json", None).await;
    res.assert_status(StatusCode::OK);
    assert!(res.body["paths"]["/tasks/view-my-tasks"].is_object());
}

#[sqlx::test]
async fn every_response_has_request_id(pool: PgPool) {
    let app = TestApp::new(pool);
    for uri in ["/health", "/nope", "/auth/me"] {
        let res = app.get(uri, None).await;
        assert!(
            res.header("x-request-id").is_some_and(|v| !v.is_empty()),
            "{uri} lacks x-request-id"
        );
    }
}
