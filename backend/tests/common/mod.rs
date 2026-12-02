//! Shared harness for integration tests.
//!
//! Each `#[sqlx::test]` gets a fresh, migrated Postgres database (created on the
//! server in `DATABASE_URL`) and the real router with an in-memory cache. Requests go
//! through `tower::ServiceExt::oneshot`, so no port is bound.

#![allow(dead_code)]

use axum::{
    body::Body,
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use taskboard_api::{cache::Cache, config::Config, AppState};
use tower::ServiceExt;
use uuid::Uuid;

pub const ADMIN_EMAIL: &str = "admin@example.com";
pub const ADMIN_PASSWORD: &str = "AdminPass123!";
pub const BOND_EMAIL: &str = "jamesbond@example.com";
pub const BOND_PASSWORD: &str = "BondPass007!";

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
}

#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl TestResponse {
    /// `error.code` of an error response.
    pub fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or_default()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    #[track_caller]
    pub fn assert_status(&self, expected: StatusCode) -> &Self {
        assert_eq!(
            self.status, expected,
            "unexpected status; body: {}",
            self.body
        );
        self
    }

    #[track_caller]
    pub fn assert_error(&self, status: StatusCode, code: &str) {
        self.assert_status(status);
        assert_eq!(
            self.error_code(),
            code,
            "unexpected error code; body: {}",
            self.body
        );
    }
}

impl TestApp {
    pub fn new(pool: PgPool) -> Self {
        Self::with_config(pool, |_| {})
    }

    pub fn with_config(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> Self {
        let mut config = Config::for_tests("unused: pool is injected");
        tweak(&mut config);
        let state = AppState::new(config, pool, Cache::memory());
        Self {
            router: taskboard_api::build_app(state.clone()),
            state,
        }
    }

    pub fn db(&self) -> &PgPool {
        &self.state.db
    }

    pub async fn request(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(json) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        self.send(builder.body(body).unwrap()).await
    }

    /// Sends a hand-built request (for raw bodies or custom headers).
    pub async fn send(&self, request: Request<Body>) -> TestResponse {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()))
        };
        TestResponse {
            status,
            headers,
            body,
        }
    }

    pub async fn get(&self, uri: &str, token: Option<&str>) -> TestResponse {
        self.request("GET", uri, token, None).await
    }

    pub async fn post(&self, uri: &str, token: Option<&str>, body: Value) -> TestResponse {
        self.request("POST", uri, token, Some(body)).await
    }

    pub async fn patch(&self, uri: &str, token: Option<&str>, body: Value) -> TestResponse {
        self.request("PATCH", uri, token, Some(body)).await
    }

    // ---------- workflow helpers ----------

    pub async fn seed(&self) -> TestResponse {
        let res = self.request("POST", "/seed/users", None, None).await;
        res.assert_status(StatusCode::OK);
        res
    }

    /// `POST /auth/login`, asserting success; returns the challenge id.
    pub async fn start_login(&self, email: &str, password: &str) -> Uuid {
        let res = self
            .post(
                "/auth/login",
                None,
                json!({ "email": email, "password": password }),
            )
            .await;
        res.assert_status(StatusCode::OK);
        res.body["login_challenge_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    }

    /// Latest verification code emailed to `email`, read from the dev outbox endpoint.
    pub async fn latest_code(&self, email: &str) -> String {
        let res = self
            .get(&format!("/dev/email-logs/latest?email={email}"), None)
            .await;
        res.assert_status(StatusCode::OK);
        res.body["code"].as_str().unwrap().to_owned()
    }

    pub async fn verify(&self, challenge_id: Uuid, code: &str) -> TestResponse {
        self.post(
            "/auth/verify-2fa",
            None,
            json!({ "login_challenge_id": challenge_id, "code": code }),
        )
        .await
    }

    /// Full login + 2FA; returns the JWT.
    pub async fn login(&self, email: &str, password: &str) -> String {
        let challenge = self.start_login(email, password).await;
        let code = self.latest_code(email).await;
        let res = self.verify(challenge, &code).await;
        res.assert_status(StatusCode::OK);
        res.body["access_token"].as_str().unwrap().to_owned()
    }

    /// Seeds users (idempotent) and returns `(admin_token, bond_token)`.
    pub async fn tokens(&self) -> (String, String) {
        self.seed().await;
        let admin = self.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
        let bond = self.login(BOND_EMAIL, BOND_PASSWORD).await;
        (admin, bond)
    }

    /// Creates a task as `token`, asserting `201`; returns the task JSON.
    pub async fn create_task(&self, token: &str, title: &str, priority: &str) -> Value {
        let res = self
            .post(
                "/tasks",
                Some(token),
                json!({ "title": title, "priority": priority }),
            )
            .await;
        res.assert_status(StatusCode::CREATED);
        res.body
    }

    /// Creates `priorities.len()` tasks; returns their ids in creation order.
    pub async fn create_tasks(&self, token: &str, priorities: &[&str]) -> Vec<String> {
        let mut ids = Vec::new();
        for (i, priority) in priorities.iter().enumerate() {
            let task = self
                .create_task(token, &format!("Task {}", i + 1), priority)
                .await;
            ids.push(task["id"].as_str().unwrap().to_owned());
        }
        ids
    }

    pub async fn assign(
        &self,
        token: &str,
        task_ids: &[String],
        assignee_email: &str,
    ) -> TestResponse {
        self.post(
            "/tasks/assign",
            Some(token),
            json!({ "task_ids": task_ids, "assignee_email": assignee_email }),
        )
        .await
    }

    pub async fn my_tasks(&self, token: &str) -> TestResponse {
        self.get("/tasks/view-my-tasks", Some(token)).await
    }

    /// Moves a challenge's expiry into the past.
    pub async fn expire_challenge(&self, challenge_id: Uuid) {
        sqlx::query(
            "UPDATE login_challenges SET expires_at = now() - interval '1 second' WHERE id = $1",
        )
        .bind(challenge_id)
        .execute(self.db())
        .await
        .unwrap();
    }
}

impl TestApp {
    pub async fn unassign(&self, token: &str, task_ids: &[String]) -> TestResponse {
        self.post(
            "/tasks/unassign",
            Some(token),
            json!({ "task_ids": task_ids }),
        )
        .await
    }
}
