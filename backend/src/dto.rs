//! Request and response bodies. Kept separate from `models` so the wire format
//! never exposes columns like `hashed_password` or `code_hash`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::models::{EmailLog, Role, TaskPriority, TaskStatus, User};

// ---------- requests ----------

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    #[schema(example = "admin@example.com")]
    pub email: String,
    #[schema(example = "AdminPass123!")]
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Verify2faRequest {
    pub login_challenge_id: Uuid,
    #[schema(example = "482913")]
    pub code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTaskRequest {
    #[schema(example = "Infiltrate SPECTRE board meeting")]
    pub title: String,
    pub description: Option<String>,
    /// Defaults to `medium`.
    pub priority: Option<TaskPriority>,
    /// Defaults to `todo`.
    pub status: Option<TaskStatus>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssignTasksRequest {
    pub task_ids: Vec<Uuid>,
    #[schema(example = "jamesbond@example.com")]
    pub assignee_email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UnassignTasksRequest {
    pub task_ids: Vec<Uuid>,
}

/// Partial update. Staff may only send `status`, and only for their own tasks.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateTaskRequest {
    pub title: Option<String>,
    /// Empty string clears the description.
    pub description: Option<String>,
    pub status: Option<TaskStatus>,
    pub priority: Option<TaskPriority>,
}

impl UpdateTaskRequest {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.status.is_none()
            && self.priority.is_none()
    }

    pub fn only_status(&self) -> bool {
        self.title.is_none() && self.description.is_none() && self.priority.is_none()
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct UsersQuery {
    /// Only return users with this role.
    pub role: Option<Role>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct EmailLogQuery {
    /// Only consider emails sent to this address.
    pub email: Option<String>,
}

// ---------- responses ----------

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserDto {
    pub id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: Role,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<User> for UserDto {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            full_name: user.full_name,
            email: user.email,
            role: user.role,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeededUser {
    #[serde(flatten)]
    pub user: UserDto,
    /// `false` when the user already existed.
    pub created: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeedResponse {
    pub users: Vec<SeededUser>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserListResponse {
    pub users: Vec<UserDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LoginResponse {
    pub login_challenge_id: Uuid,
    pub expires_at: DateTime<Utc>,
    #[schema(example = "Verification code sent to a***@example.com")]
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    #[schema(example = "Bearer")]
    pub token_type: String,
    /// Seconds until the token expires.
    pub expires_in: u64,
    pub user: UserDto,
}

/// A task as returned by the API: foreign keys resolved to user emails.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct TaskDto {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    #[schema(example = "admin@example.com")]
    pub created_by: String,
    #[schema(example = "jamesbond@example.com")]
    pub assigned_to: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskListResponse {
    pub tasks: Vec<TaskDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssignTasksResponse {
    pub assignee: UserDto,
    pub tasks: Vec<TaskDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MyTasksUser {
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MyTasksSummary {
    pub total_assigned_tasks: usize,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct CacheMeta {
    pub hit: bool,
}

/// What gets cached per user for `GET /tasks/view-my-tasks`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksSnapshot {
    pub user: MyTasksUser,
    pub tasks: Vec<TaskDto>,
    pub summary: MyTasksSummary,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyTasksResponse {
    pub user: MyTasksUser,
    pub tasks: Vec<TaskDto>,
    pub summary: MyTasksSummary,
    pub cache: CacheMeta,
}

impl MyTasksResponse {
    pub fn new(snapshot: MyTasksSnapshot, hit: bool) -> Self {
        Self {
            user: snapshot.user,
            tasks: snapshot.tasks,
            summary: snapshot.summary,
            cache: CacheMeta { hit },
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmailLogDto {
    pub id: Uuid,
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Verification code parsed from the body, for convenience in dev tooling.
    #[schema(example = "482913")]
    pub code: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<EmailLog> for EmailLogDto {
    fn from(log: EmailLog) -> Self {
        Self {
            code: crate::auth::otp::extract_code(&log.body),
            id: log.id,
            to: log.recipient,
            subject: log.subject,
            body: log.body,
            created_at: log.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusResponse {
    #[schema(example = "ok")]
    pub status: String,
}
