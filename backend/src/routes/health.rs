use axum::Json;

use crate::dto::StatusResponse;

/// Liveness probe.
#[utoipa::path(get, path = "/health", tag = "system", responses((status = 200, body = StatusResponse)))]
pub async fn health() -> Json<StatusResponse> {
    Json(StatusResponse {
        status: "ok".into(),
    })
}
