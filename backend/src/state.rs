use std::sync::Arc;

use sqlx::PgPool;

use crate::{cache::Cache, config::Config, email::Mailer};

/// Shared, cheaply clonable application state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cache: Cache,
    pub mailer: Mailer,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn new(config: Config, db: PgPool, cache: Cache) -> Self {
        let mailer = Mailer::new(config.log_format);
        Self {
            db,
            cache,
            mailer,
            config: Arc::new(config),
        }
    }
}
