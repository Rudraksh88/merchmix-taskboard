//! HTTP handlers. Each one extracts input, calls a service and shapes the response.

pub mod auth;
pub mod dev;
pub mod health;
pub mod tasks;
pub mod users;

use axum::{
    routing::{get, patch, post},
    Router,
};

use crate::state::AppState;

pub fn router(dev_routes: bool) -> Router<AppState> {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/auth/login", post(auth::login))
        .route("/auth/verify-2fa", post(auth::verify_2fa))
        .route("/auth/me", get(auth::me))
        .route("/users", get(users::list))
        .route("/tasks", get(tasks::list).post(tasks::create))
        .route("/tasks/assign", post(tasks::assign))
        .route("/tasks/unassign", post(tasks::unassign))
        .route("/tasks/view-my-tasks", get(tasks::view_my_tasks))
        .route("/tasks/{id}", patch(tasks::update));

    if dev_routes {
        api.merge(dev::router())
    } else {
        api
    }
}
