//! Development mail delivery using the outbox pattern.
//!
//! [`Mailer::queue_login_code`] writes the message to `email_logs` inside the caller's
//! transaction, so a challenge and its email are committed together. After commit,
//! [`Mailer::deliver`] "sends" it, which in development means printing it to the
//! console. A production build would swap `deliver` for an SMTP/API client.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;

use crate::{config::LogFormat, db, logging, models::User};

#[derive(Debug, Clone)]
pub struct Mailer {
    log_format: LogFormat,
}

/// A queued message, ready to be delivered once its transaction commits.
#[derive(Debug)]
pub struct OutgoingMail {
    pub to: String,
    pub subject: String,
    code: String,
    expires_at: DateTime<Utc>,
}

pub const LOGIN_CODE_SUBJECT: &str = "Your TaskBoard verification code";

impl Mailer {
    pub fn new(log_format: LogFormat) -> Self {
        Self { log_format }
    }

    pub async fn queue_login_code(
        &self,
        conn: &mut PgConnection,
        user: &User,
        code: &str,
        expires_at: DateTime<Utc>,
        ttl_minutes: u64,
    ) -> sqlx::Result<OutgoingMail> {
        let body = format!(
            "Hi {name},\n\n\
             Your TaskBoard verification code is {code}.\n\
             It expires in {ttl_minutes} minutes and can only be used once.\n\n\
             If you did not try to sign in, you can ignore this email.",
            name = user.full_name,
        );
        db::email_logs::insert(conn, &user.email, LOGIN_CODE_SUBJECT, &body).await?;
        Ok(OutgoingMail {
            to: user.email.clone(),
            subject: LOGIN_CODE_SUBJECT.to_owned(),
            code: code.to_owned(),
            expires_at,
        })
    }

    pub fn deliver(&self, mail: &OutgoingMail) {
        logging::print_dev_mail(
            self.log_format,
            &mail.to,
            &mail.subject,
            &mail.code,
            mail.expires_at,
        );
    }
}
