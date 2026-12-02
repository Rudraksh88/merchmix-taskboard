//! SQL access, one module per table. Functions take any executor so callers can run
//! them on the pool or inside a transaction.

pub mod challenges;
pub mod email_logs;
pub mod tasks;
pub mod users;

use sqlx::PgPool;

/// Dev-only: wipe tasks, challenges and the email outbox, keeping users.
pub async fn reset_dev_data(db: &PgPool) -> sqlx::Result<()> {
    sqlx::query("TRUNCATE tasks, login_challenges, email_logs")
        .execute(db)
        .await?;
    Ok(())
}
