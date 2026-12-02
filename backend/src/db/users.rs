use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{Role, User};

pub async fn find_by_email(db: impl PgExecutor<'_>, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "SELECT id, full_name, email, hashed_password, role, created_at, updated_at
         FROM users WHERE email = $1",
    )
    .bind(email)
    .fetch_optional(db)
    .await
}

pub async fn find_by_id(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "SELECT id, full_name, email, hashed_password, role, created_at, updated_at
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Inserts the user unless the email is taken; `None` means it already existed.
pub async fn insert_if_absent(
    db: impl PgExecutor<'_>,
    full_name: &str,
    email: &str,
    hashed_password: &str,
    role: Role,
) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "INSERT INTO users (id, full_name, email, hashed_password, role)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (email) DO NOTHING
         RETURNING id, full_name, email, hashed_password, role, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(full_name)
    .bind(email)
    .bind(hashed_password)
    .bind(role)
    .fetch_optional(db)
    .await
}

pub async fn list(db: impl PgExecutor<'_>, role: Option<Role>) -> sqlx::Result<Vec<User>> {
    sqlx::query_as(
        "SELECT id, full_name, email, hashed_password, role, created_at, updated_at
         FROM users WHERE ($1::user_role IS NULL OR role = $1)
         ORDER BY created_at, email",
    )
    .bind(role)
    .fetch_all(db)
    .await
}
