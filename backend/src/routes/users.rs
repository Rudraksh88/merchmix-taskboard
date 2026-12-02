use axum::{extract::State, Json};

use crate::{
    auth::AuthUser,
    db::users,
    dto::{UserListResponse, UsersQuery},
    error::{AppResult, ErrorBody},
    extract::ApiQuery,
    state::AppState,
};

/// Lists users (admin only), e.g. `?role=staff` for the assignment picker.
#[utoipa::path(
    get, path = "/users", tag = "users",
    params(UsersQuery),
    security(("bearer" = [])),
    responses(
        (status = 200, body = UserListResponse),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    ApiQuery(query): ApiQuery<UsersQuery>,
) -> AppResult<Json<UserListResponse>> {
    user.require_admin("Only admins can list users")?;
    let users = users::list(&state.db, query.role).await?;
    Ok(Json(UserListResponse {
        users: users.into_iter().map(Into::into).collect(),
    }))
}
