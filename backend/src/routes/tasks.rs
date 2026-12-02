use axum::{
    extract::State,
    http::{HeaderName, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    dto::{
        AssignTasksRequest, AssignTasksResponse, CreateTaskRequest, MyTasksResponse, TaskDto,
        TaskListResponse, UnassignTasksRequest, UpdateTaskRequest,
    },
    error::{AppError, AppResult, ErrorBody},
    extract::{ApiJson, ApiPath},
    logging::CACHE_HEADER,
    services::tasks::{self as service, ASSIGN_FORBIDDEN, CREATE_FORBIDDEN, UNASSIGN_FORBIDDEN},
    state::AppState,
};

/// All tasks, newest first (admin only).
#[utoipa::path(
    get, path = "/tasks", tag = "tasks",
    security(("bearer" = [])),
    responses(
        (status = 200, body = TaskListResponse),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<TaskListResponse>> {
    let tasks = service::list_all(&state, &user).await?;
    Ok(Json(TaskListResponse { tasks }))
}

/// Creates a task (admin only). Staff receive `403 Forbidden`.
#[utoipa::path(
    post, path = "/tasks", tag = "tasks",
    request_body = CreateTaskRequest,
    security(("bearer" = [])),
    responses(
        (status = 201, description = "Created", body = TaskDto),
        (status = 401, body = ErrorBody),
        (status = 403, description = "Caller is not an admin", body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    payload: Result<ApiJson<CreateTaskRequest>, AppError>,
) -> AppResult<(StatusCode, Json<TaskDto>)> {
    // Authorize before looking at the body, so non-admins get 403 even for bad input.
    user.require_admin(CREATE_FORBIDDEN)?;
    let ApiJson(req) = payload?;
    let task = service::create(&state, &user, req).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

/// Assigns the selected tasks to one user, all or nothing (admin only).
#[utoipa::path(
    post, path = "/tasks/assign", tag = "tasks",
    request_body = AssignTasksRequest,
    security(("bearer" = [])),
    responses(
        (status = 200, body = AssignTasksResponse),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, description = "Unknown task id or assignee", body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn assign(
    State(state): State<AppState>,
    user: AuthUser,
    payload: Result<ApiJson<AssignTasksRequest>, AppError>,
) -> AppResult<Json<AssignTasksResponse>> {
    user.require_admin(ASSIGN_FORBIDDEN)?;
    let ApiJson(req) = payload?;
    Ok(Json(service::assign(&state, &user, req).await?))
}

/// Clears the assignee of the selected tasks, all or nothing (admin only).
/// Already-unassigned tasks are accepted and left unchanged.
#[utoipa::path(
    post, path = "/tasks/unassign", tag = "tasks",
    request_body = UnassignTasksRequest,
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The tasks, now unassigned", body = TaskListResponse),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, description = "Unknown task id", body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn unassign(
    State(state): State<AppState>,
    user: AuthUser,
    payload: Result<ApiJson<UnassignTasksRequest>, AppError>,
) -> AppResult<Json<TaskListResponse>> {
    user.require_admin(UNASSIGN_FORBIDDEN)?;
    let ApiJson(req) = payload?;
    let tasks = service::unassign(&state, &user, req).await?;
    Ok(Json(TaskListResponse { tasks }))
}

/// Partially updates a task. Admin: any field. Staff: only `status` of their own tasks.
#[utoipa::path(
    patch, path = "/tasks/{id}", tag = "tasks",
    params(("id" = Uuid, Path, description = "Task id")),
    request_body = UpdateTaskRequest,
    security(("bearer" = [])),
    responses(
        (status = 200, body = TaskDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(req): ApiJson<UpdateTaskRequest>,
) -> AppResult<Json<TaskDto>> {
    Ok(Json(service::update(&state, &user, id, req).await?))
}

/// Tasks assigned to the caller, cached per user. `cache.hit` (and the `x-cache`
/// header) tell whether the response came from the cache.
#[utoipa::path(
    get, path = "/tasks/view-my-tasks", tag = "tasks",
    security(("bearer" = [])),
    responses(
        (status = 200, body = MyTasksResponse, headers(("x-cache" = String, description = "HIT or MISS"))),
        (status = 401, body = ErrorBody),
    )
)]
pub async fn view_my_tasks(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<impl IntoResponse> {
    let response: MyTasksResponse = service::my_tasks(&state, &user).await?;
    let cache_status = HeaderValue::from_static(if response.cache.hit { "HIT" } else { "MISS" });
    Ok((
        [(HeaderName::from_static(CACHE_HEADER), cache_status)],
        Json(response),
    ))
}
