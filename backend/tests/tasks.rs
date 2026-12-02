//! Task and user-listing endpoints.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn create_applies_defaults_and_trims_title(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let res = app
        .post("/tasks", Some(&admin), json!({ "title": "  Plan heist  " }))
        .await;
    res.assert_status(StatusCode::CREATED);
    assert_eq!(res.body["title"], "Plan heist");
    assert_eq!(res.body["status"], "todo");
    assert_eq!(res.body["priority"], "medium");
    assert_eq!(res.body["created_by"], ADMIN_EMAIL);
    assert!(res.body["assigned_to"].is_null());
}

#[sqlx::test]
async fn create_forbidden_for_staff_with_message(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, bond) = app.tokens().await;
    let res = app
        .post("/tasks", Some(&bond), json!({ "title": "x" }))
        .await;
    res.assert_error(StatusCode::FORBIDDEN, "forbidden");
    assert_eq!(res.body["error"]["message"], "Only admins can create tasks");
}

#[sqlx::test]
async fn create_staff_gets_403_even_with_invalid_body(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, bond) = app.tokens().await;
    app.post(
        "/tasks",
        Some(&bond),
        json!({ "title": "", "priority": "bogus" }),
    )
    .await
    .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

#[sqlx::test]
async fn create_without_token_is_401(pool: PgPool) {
    let app = TestApp::new(pool);
    app.post("/tasks", None, json!({ "title": "x" }))
        .await
        .assert_error(StatusCode::UNAUTHORIZED, "unauthorized");
}

#[sqlx::test]
async fn create_rejects_bad_input(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    for body in [
        json!({ "title": "   " }),
        json!({ "title": "x".repeat(201) }),
        json!({ "title": "ok", "priority": "urgent" }),
    ] {
        app.post("/tasks", Some(&admin), body)
            .await
            .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
    }
    // Boundary: 200 chars is fine.
    app.post("/tasks", Some(&admin), json!({ "title": "x".repeat(200) }))
        .await
        .assert_status(StatusCode::CREATED);
}

#[sqlx::test]
async fn list_all_admin_sees_everything_staff_forbidden(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low", "high", "medium"]).await;
    app.assign(&admin, &ids[..1], BOND_EMAIL)
        .await
        .assert_status(StatusCode::OK);
    let res = app.get("/tasks", Some(&admin)).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["tasks"].as_array().unwrap().len(), 3);
    app.get("/tasks", Some(&bond))
        .await
        .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

#[sqlx::test]
async fn assign_three_of_five(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app
        .create_tasks(&admin, &["low", "low", "medium", "high", "high"])
        .await;
    let res = app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["assignee"]["email"], BOND_EMAIL);
    let tasks = res.body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks.iter().all(|t| t["assigned_to"] == BOND_EMAIL));
    let all = app.get("/tasks", Some(&admin)).await;
    let assigned = all.body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| !t["assigned_to"].is_null())
        .count();
    assert_eq!(assigned, 3);
}

#[sqlx::test]
async fn assign_empty_ids_is_422(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    app.assign(&admin, &[], BOND_EMAIL)
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
}

#[sqlx::test]
async fn assign_unknown_task_is_404_and_assigns_nothing(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let mut ids = app.create_tasks(&admin, &["low", "medium"]).await;
    ids.push(Uuid::new_v4().to_string());
    app.assign(&admin, &ids, BOND_EMAIL)
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
    let all = app.get("/tasks", Some(&admin)).await;
    assert!(all.body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["assigned_to"].is_null()));
}

#[sqlx::test]
async fn assign_unknown_assignee_is_404(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, "ghost@example.com")
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn assign_forbidden_for_staff(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&bond, &ids, BOND_EMAIL)
        .await
        .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

#[sqlx::test]
async fn patch_admin_changes_any_field(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    let res = app
        .patch(
            &format!("/tasks/{}", ids[0]),
            Some(&admin),
            json!({ "title": "New", "priority": "high", "status": "in_progress", "description": "Details" }),
        )
        .await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["title"], "New");
    assert_eq!(res.body["priority"], "high");
    assert_eq!(res.body["status"], "in_progress");
    assert_eq!(res.body["description"], "Details");
}

#[sqlx::test]
async fn patch_staff_can_change_status_of_own_task(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    let res = app
        .patch(
            &format!("/tasks/{}", ids[0]),
            Some(&bond),
            json!({ "status": "done" }),
        )
        .await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["status"], "done");
}

#[sqlx::test]
async fn patch_staff_cannot_change_title(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL).await;
    app.patch(
        &format!("/tasks/{}", ids[0]),
        Some(&bond),
        json!({ "title": "Hacked" }),
    )
    .await
    .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

#[sqlx::test]
async fn patch_staff_cannot_touch_unassigned_task(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.patch(
        &format!("/tasks/{}", ids[0]),
        Some(&bond),
        json!({ "status": "done" }),
    )
    .await
    .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

#[sqlx::test]
async fn patch_unknown_id_is_404(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    app.patch(
        &format!("/tasks/{}", Uuid::new_v4()),
        Some(&admin),
        json!({ "status": "done" }),
    )
    .await
    .assert_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn patch_empty_body_and_unknown_field_are_422(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    let uri = format!("/tasks/{}", ids[0]);
    app.patch(&uri, Some(&admin), json!({}))
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
    app.patch(&uri, Some(&admin), json!({ "assigned_to": "x" }))
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
}

#[sqlx::test]
async fn patch_non_uuid_id_is_400(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    app.patch(
        "/tasks/not-a-uuid",
        Some(&admin),
        json!({ "status": "done" }),
    )
    .await
    .assert_error(StatusCode::BAD_REQUEST, "bad_request");
}

#[sqlx::test]
async fn users_filter_by_role(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let res = app.get("/users?role=staff", Some(&admin)).await;
    res.assert_status(StatusCode::OK);
    let users = res.body["users"].as_array().unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0]["email"], BOND_EMAIL);
    app.get("/users?role=staff", Some(&bond))
        .await
        .assert_error(StatusCode::FORBIDDEN, "forbidden");
}

// ---------- POST /tasks/unassign ----------

#[sqlx::test]
async fn unassign_clears_assignee(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app
        .create_tasks(&admin, &["high", "medium", "low", "low"])
        .await;
    app.assign(&admin, &ids, BOND_EMAIL)
        .await
        .assert_status(StatusCode::OK);

    let res = app.unassign(&admin, &ids[3..]).await;
    res.assert_status(StatusCode::OK);
    let tasks = res.body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["id"], ids[3]);
    assert!(tasks[0]["assigned_to"].is_null());

    let all = app.get("/tasks", Some(&admin)).await;
    let still_assigned = all.body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["assigned_to"] == BOND_EMAIL)
        .count();
    assert_eq!(still_assigned, 3);
}

#[sqlx::test]
async fn unassign_already_unassigned_task_is_ok(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    let res = app.unassign(&admin, &ids).await;
    res.assert_status(StatusCode::OK);
    assert!(res.body["tasks"][0]["assigned_to"].is_null());
}

#[sqlx::test]
async fn unassign_unknown_task_is_404_and_changes_nothing(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL)
        .await
        .assert_status(StatusCode::OK);

    let ghost = Uuid::new_v4().to_string();
    app.unassign(&admin, &[ids[0].clone(), ghost])
        .await
        .assert_error(StatusCode::NOT_FOUND, "not_found");

    let all = app.get("/tasks", Some(&admin)).await;
    assert_eq!(all.body["tasks"][0]["assigned_to"], BOND_EMAIL);
}

#[sqlx::test]
async fn unassign_empty_ids_is_422(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _) = app.tokens().await;
    app.unassign(&admin, &[])
        .await
        .assert_error(StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
}

#[sqlx::test]
async fn unassign_forbidden_for_staff(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, bond) = app.tokens().await;
    let ids = app.create_tasks(&admin, &["low"]).await;
    app.assign(&admin, &ids, BOND_EMAIL)
        .await
        .assert_status(StatusCode::OK);

    let res = app.unassign(&bond, &ids).await;
    res.assert_error(StatusCode::FORBIDDEN, "forbidden");
    assert_eq!(
        res.body["error"]["message"],
        "Only admins can unassign tasks"
    );
}
