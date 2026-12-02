use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::models::EmailLog;

pub async fn insert(
    conn: &mut PgConnection,
    recipient: &str,
    subject: &str,
    body: &str,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO email_logs (id, recipient, subject, body) VALUES ($1, $2, $3, $4)")
        .bind(Uuid::new_v4())
        .bind(recipient)
        .bind(subject)
        .bind(body)
        .execute(conn)
        .await?;
    Ok(())
}

/// Most recent email, optionally only for one recipient.
pub async fn latest(
    db: impl PgExecutor<'_>,
    recipient: Option<&str>,
) -> sqlx::Result<Option<EmailLog>> {
    sqlx::query_as(
        "SELECT id, recipient, subject, body, created_at FROM email_logs
         WHERE ($1::text IS NULL OR recipient = $1)
         ORDER BY created_at DESC, id
         LIMIT 1",
    )
    .bind(recipient)
    .fetch_optional(db)
    .await
}
