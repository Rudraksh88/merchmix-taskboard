use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::models::LoginChallenge;

pub async fn insert(
    conn: &mut PgConnection,
    id: Uuid,
    user_id: Uuid,
    code_hash: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO login_challenges (id, user_id, code_hash, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(user_id)
    .bind(code_hash)
    .bind(expires_at)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn find(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<LoginChallenge>> {
    sqlx::query_as(
        "SELECT id, user_id, code_hash, attempts, expires_at, consumed_at, created_at
         FROM login_challenges WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Atomically counts one verification attempt. Returns `false` when the challenge is
/// already consumed or out of attempts, so parallel guesses can never exceed the limit.
pub async fn reserve_attempt(
    db: impl PgExecutor<'_>,
    id: Uuid,
    max_attempts: i32,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE login_challenges SET attempts = attempts + 1
         WHERE id = $1 AND consumed_at IS NULL AND attempts < $2",
    )
    .bind(id)
    .bind(max_attempts)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Marks the challenge used. Returns the user id only for the single caller that wins,
/// and only while the challenge is still unexpired.
pub async fn consume(
    db: impl PgExecutor<'_>,
    id: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "UPDATE login_challenges SET consumed_at = $2
         WHERE id = $1 AND consumed_at IS NULL AND expires_at > $2
         RETURNING user_id",
    )
    .bind(id)
    .bind(now)
    .fetch_optional(db)
    .await
}
