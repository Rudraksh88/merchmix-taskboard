use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{
    dto::TaskDto,
    models::{Task, TaskPriority, TaskStatus},
};

/// Task columns with creator/assignee ids resolved to emails, matching [`TaskDto`].
macro_rules! select_task_dto {
    () => {
        "SELECT t.id, t.title, t.description, t.status, t.priority,
                creator.email AS created_by, assignee.email AS assigned_to,
                t.created_at, t.updated_at
         FROM tasks t
         JOIN users creator ON creator.id = t.created_by_id
         LEFT JOIN users assignee ON assignee.id = t.assigned_to_id"
    };
}

pub struct NewTask<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub created_by_id: Uuid,
}

/// Fields to change; `None` leaves the column untouched.
#[derive(Debug, Default)]
pub struct TaskChanges {
    pub title: Option<String>,
    /// `Some(None)` clears the description.
    pub description: Option<Option<String>>,
    pub status: Option<TaskStatus>,
    pub priority: Option<TaskPriority>,
}

pub async fn insert(db: impl PgExecutor<'_>, task: NewTask<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO tasks (id, title, description, status, priority, created_by_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(task.title)
    .bind(task.description)
    .bind(task.status)
    .bind(task.priority)
    .bind(task.created_by_id)
    .fetch_one(db)
    .await
}

pub async fn find(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<Task>> {
    sqlx::query_as(
        "SELECT id, title, description, status, priority, created_by_id, assigned_to_id, created_at, updated_at
         FROM tasks WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_dto(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<TaskDto>> {
    sqlx::query_as(concat!(select_task_dto!(), " WHERE t.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// Every task, newest first.
pub async fn list_all(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<TaskDto>> {
    sqlx::query_as(concat!(
        select_task_dto!(),
        " ORDER BY t.created_at DESC, t.id"
    ))
    .fetch_all(db)
    .await
}

pub async fn list_by_ids(db: impl PgExecutor<'_>, ids: &[Uuid]) -> sqlx::Result<Vec<TaskDto>> {
    sqlx::query_as(concat!(
        select_task_dto!(),
        " WHERE t.id = ANY($1) ORDER BY t.created_at, t.id"
    ))
    .bind(ids)
    .fetch_all(db)
    .await
}

/// Tasks assigned to `user_id`: high priority first, then oldest first.
pub async fn list_assigned_to(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> sqlx::Result<Vec<TaskDto>> {
    sqlx::query_as(concat!(
        select_task_dto!(),
        " WHERE t.assigned_to_id = $1 ORDER BY t.priority DESC, t.created_at, t.id"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Row-locks the given tasks and returns `(id, current assignee)` for each that exists.
pub async fn lock_for_assignment(
    conn: &mut PgConnection,
    ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Option<Uuid>)>> {
    sqlx::query_as("SELECT id, assigned_to_id FROM tasks WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(ids)
        .fetch_all(conn)
        .await
}

pub async fn assign(conn: &mut PgConnection, ids: &[Uuid], assignee_id: Uuid) -> sqlx::Result<u64> {
    let result =
        sqlx::query("UPDATE tasks SET assigned_to_id = $1, updated_at = now() WHERE id = ANY($2)")
            .bind(assignee_id)
            .bind(ids)
            .execute(conn)
            .await?;
    Ok(result.rows_affected())
}

/// Clears the assignee; tasks that are already unassigned keep their `updated_at`.
pub async fn unassign(conn: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<u64> {
    let result = sqlx::query(
        "UPDATE tasks SET assigned_to_id = NULL, updated_at = now()
         WHERE id = ANY($1) AND assigned_to_id IS NOT NULL",
    )
    .bind(ids)
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

pub async fn update(
    db: impl PgExecutor<'_>,
    id: Uuid,
    changes: &TaskChanges,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE tasks SET
             title       = COALESCE($2, title),
             description = CASE WHEN $3 THEN $4 ELSE description END,
             status      = COALESCE($5, status),
             priority    = COALESCE($6, priority),
             updated_at  = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(changes.title.as_deref())
    .bind(changes.description.is_some())
    .bind(changes.description.clone().flatten())
    .bind(changes.status)
    .bind(changes.priority)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}
