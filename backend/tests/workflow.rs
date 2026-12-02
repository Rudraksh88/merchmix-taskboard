//! The assignment's end-to-end validation workflow, steps 1-11.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn full_validation_workflow(pool: PgPool) {
    let app = TestApp::new(pool);

    // 1. Create Admin and James Bond.
    let seeded = app.seed().await;
    assert_eq!(seeded.body["users"].as_array().unwrap().len(), 2);

    // 2. Admin login returns a challenge, not a JWT.
    let res = app
        .post(
            "/auth/login",
            None,
            json!({ "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD }),
        )
        .await;
    res.assert_status(StatusCode::OK);
    assert!(res.body.get("access_token").is_none());
    let challenge = res.body["login_challenge_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    // 3-4. Code from the dev email log, then verify to get the Admin JWT.
    let code = app.latest_code(ADMIN_EMAIL).await;
    let res = app.verify(challenge, &code).await;
    res.assert_status(StatusCode::OK);
    assert_eq!(res.body["user"]["role"], "admin");
    let admin = res.body["access_token"].as_str().unwrap().to_owned();

    // 5. Exactly 5 tasks.
    let ids = app
        .create_tasks(&admin, &["high", "medium", "low", "medium", "low"])
        .await;
    let all = app.get("/tasks", Some(&admin)).await;
    assert_eq!(all.body["tasks"].as_array().unwrap().len(), 5);

    // 6. Exactly 3 assigned to James Bond.
    app.assign(&admin, &ids[..3], BOND_EMAIL)
        .await
        .assert_status(StatusCode::OK);

    // 7-8. James Bond login + 2FA.
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;

    // 9. James Bond cannot create tasks.
    app.post(
        "/tasks",
        Some(&bond),
        json!({ "title": "Go rogue", "priority": "high" }),
    )
    .await
    .assert_error(StatusCode::FORBIDDEN, "forbidden");

    // 10. Exactly his 3 tasks, from the database.
    let first = app.my_tasks(&bond).await;
    first.assert_status(StatusCode::OK);
    assert_eq!(
        first.body["user"],
        json!({ "email": BOND_EMAIL, "role": "staff" })
    );
    assert_eq!(first.body["summary"]["total_assigned_tasks"], 3);
    assert_eq!(first.body["cache"]["hit"], false);
    let tasks = first.body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    let priorities: Vec<_> = tasks
        .iter()
        .map(|t| t["priority"].as_str().unwrap())
        .collect();
    assert_eq!(priorities, ["high", "medium", "low"]);
    for task in tasks {
        assert_eq!(task["status"], "todo");
        assert_eq!(task["assigned_to"], BOND_EMAIL);
        assert!(ids[..3].contains(&task["id"].as_str().unwrap().to_owned()));
    }

    // 11. Second call is served from cache with identical data.
    let second = app.my_tasks(&bond).await;
    assert_eq!(second.body["cache"]["hit"], true);
    assert_eq!(second.header("x-cache"), Some("HIT"));
    assert_eq!(second.body["tasks"], first.body["tasks"]);
}
