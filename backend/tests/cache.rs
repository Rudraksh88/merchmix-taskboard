//! Per-user cache behavior of GET /tasks/view-my-tasks.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn first_call_misses_then_hits(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low", "high"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    let first = app.my_tasks(&bond).await;
    first.assert_status(StatusCode::OK);
    assert_eq!(first.body["cache"]["hit"], false);
    assert_eq!(first.header("x-cache"), Some("MISS"));
    let second = app.my_tasks(&bond).await;
    assert_eq!(second.body["cache"]["hit"], true);
    assert_eq!(second.header("x-cache"), Some("HIT"));
}

#[sqlx::test]
async fn staff_sees_only_own_tasks(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app
        .create_tasks(&admin, &["low", "medium", "high", "low"])
        .await;
    app.assign(&admin, &ids[..2], BOND_EMAIL).await;
    app.assign(&admin, &ids[2..], ADMIN_EMAIL).await;
    let res = app.my_tasks(&bond).await;
    assert_eq!(res.body["summary"]["total_assigned_tasks"], 2);
    let tasks = res.body["tasks"].as_array().unwrap();
    assert!(tasks.iter().all(|t| t["assigned_to"] == BOND_EMAIL));
    assert_eq!(
        app.my_tasks(&admin).await.body["summary"]["total_assigned_tasks"],
        2
    );
}

#[sqlx::test]
async fn empty_list_has_total_zero(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, bond) = app.tokens().await;
    let res = app.my_tasks(&bond).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["summary"]["total_assigned_tasks"], 0);
    assert!(res.body["tasks"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn assigning_invalidates_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low", "medium"]).await;
    app.assign(&admin, &ids[..1], BOND_EMAIL).await;
    app.my_tasks(&bond).await;
    assert_eq!(app.my_tasks(&bond).await.body["cache"]["hit"], true);
    app.assign(&admin, &ids[1..], BOND_EMAIL).await;
    let res = app.my_tasks(&bond).await;
    assert_eq!(res.body["cache"]["hit"], false);
    assert_eq!(res.body["summary"]["total_assigned_tasks"], 2);
}

#[sqlx::test]
async fn patch_status_invalidates_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    app.my_tasks(&bond).await;
    app.patch(
        &format!("/tasks/{}", ids[0]),
        Some(&bond),
        json!({ "status": "done" }),
    )
    .await
    .assert_status(StatusCode::OK);
    let res = app.my_tasks(&bond).await;
    assert_eq!(res.body["cache"]["hit"], false);
    assert_eq!(res.body["tasks"][0]["status"], "done");
}

#[sqlx::test]
async fn reassign_invalidates_both_users(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    app.my_tasks(&bond).await;
    app.my_tasks(&admin).await;
    assert_eq!(app.my_tasks(&bond).await.body["cache"]["hit"], true);
    assert_eq!(app.my_tasks(&admin).await.body["cache"]["hit"], true);

    app.assign(&admin, &ids, ADMIN_EMAIL)
        .await
        .assert_status(StatusCode::OK);
    let bond_res = app.my_tasks(&bond).await;
    assert_eq!(bond_res.body["cache"]["hit"], false);
    assert_eq!(bond_res.body["summary"]["total_assigned_tasks"], 0);
    let admin_res = app.my_tasks(&admin).await;
    assert_eq!(admin_res.body["cache"]["hit"], false);
    assert_eq!(admin_res.body["summary"]["total_assigned_tasks"], 1);
}

#[sqlx::test]
async fn caches_are_per_user(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    app.my_tasks(&bond).await;
    assert_eq!(app.my_tasks(&bond).await.body["cache"]["hit"], true);
    assert_eq!(app.my_tasks(&admin).await.body["cache"]["hit"], false);
}

#[sqlx::test]
async fn dev_reset_clears_tasks_and_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low", "high"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    app.my_tasks(&bond).await;
    assert_eq!(app.my_tasks(&bond).await.body["cache"]["hit"], true);

    let res = app.post("/dev/reset", None, json!({})).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["status"], "reset");

    let after = app.my_tasks(&bond).await;
    assert_eq!(after.body["cache"]["hit"], false);
    assert_eq!(after.body["summary"]["total_assigned_tasks"], 0);
    let all = app.get("/tasks", Some(&admin)).await;
    assert!(all.body["tasks"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn unassign_invalidates_previous_assignee_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app
        .create_tasks(&admin, &["high", "medium", "low", "low"])
        .await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    app.my_tasks(&bond).await;
    assert_eq!(app.my_tasks(&bond).await.body["cache"]["hit"], true);

    app.unassign(&admin, &ids[3..])
        .await
        .assert_status(StatusCode::OK);

    let res = app.my_tasks(&bond).await;
    assert_eq!(res.body["cache"]["hit"], false);
    assert_eq!(res.body["summary"]["total_assigned_tasks"], 3);
}
