use std::{env, net::SocketAddr, time::Duration};

use anyhow::{bail, Context};

/// Output style for request and application logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// Colored, column-aligned terminal output for local development.
    Pretty,
    /// One JSON object per line, for log shippers.
    Json,
}

/// Runtime configuration, read once at startup from the environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub jwt_secret: String,
    pub jwt_ttl: Duration,
    pub otp_secret: String,
    pub otp_ttl: Duration,
    pub otp_max_attempts: i32,
    pub redis_url: Option<String>,
    pub cache_ttl: Duration,
    /// Mounts `/seed/*` and `/dev/*`. Must be off outside local development.
    pub dev_routes: bool,
    pub cors_origins: Vec<String>,
    pub log_format: LogFormat,
}

const MIN_SECRET_LEN: usize = 32;

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let config = Self {
            database_url: required("DATABASE_URL")?,
            bind_addr: optional("APP_ADDR", "127.0.0.1:8080")
                .parse()
                .context("APP_ADDR must look like 127.0.0.1:8080")?,
            jwt_secret: required("JWT_SECRET")?,
            jwt_ttl: Duration::from_secs(parse_num("JWT_TTL_SECS", 3600)?),
            otp_secret: required("OTP_SECRET")?,
            otp_ttl: Duration::from_secs(parse_num("OTP_TTL_SECS", 300)?),
            otp_max_attempts: parse_num("OTP_MAX_ATTEMPTS", 5)?,
            redis_url: env::var("REDIS_URL").ok().filter(|v| !v.trim().is_empty()),
            cache_ttl: Duration::from_secs(parse_num("CACHE_TTL_SECS", 300)?),
            dev_routes: parse_bool("DEV_ROUTES", false)?,
            cors_origins: optional("CORS_ORIGINS", "http://localhost:5173")
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
            log_format: match optional("LOG_FORMAT", "pretty").as_str() {
                "pretty" => LogFormat::Pretty,
                "json" => LogFormat::Json,
                other => bail!("LOG_FORMAT must be `pretty` or `json`, got `{other}`"),
            },
        };
        config.validate()?;
        Ok(config)
    }

    /// Deterministic configuration for integration tests (in-memory cache, dev routes on).
    pub fn for_tests(database_url: impl Into<String>) -> Self {
        Self {
            database_url: database_url.into(),
            bind_addr: "127.0.0.1:0".parse().expect("valid socket address"),
            jwt_secret: "test-jwt-secret-that-is-long-enough-0123456789".into(),
            jwt_ttl: Duration::from_secs(3600),
            otp_secret: "test-otp-secret-that-is-long-enough-0123456789".into(),
            otp_ttl: Duration::from_secs(300),
            otp_max_attempts: 5,
            redis_url: None,
            cache_ttl: Duration::from_secs(300),
            dev_routes: true,
            cors_origins: vec!["http://localhost:5173".into()],
            log_format: LogFormat::Json,
        }
    }

    fn validate(&self) -> anyhow::Result<()> {
        for (name, value) in [
            ("JWT_SECRET", &self.jwt_secret),
            ("OTP_SECRET", &self.otp_secret),
        ] {
            if value.len() < MIN_SECRET_LEN {
                bail!("{name} must be at least {MIN_SECRET_LEN} characters");
            }
        }
        if self.jwt_secret == self.otp_secret {
            bail!("JWT_SECRET and OTP_SECRET must differ");
        }
        if self.otp_max_attempts < 1 {
            bail!("OTP_MAX_ATTEMPTS must be at least 1");
        }
        Ok(())
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("{name} is not set (see .env.example)"))
}

fn optional(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn parse_num<T: std::str::FromStr>(name: &str, default: T) -> anyhow::Result<T> {
    match env::var(name) {
        Ok(raw) => raw
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("{name} must be a number, got `{raw}`")),
        Err(_) => Ok(default),
    }
}

fn parse_bool(name: &str, default: bool) -> anyhow::Result<bool> {
    match env::var(name).map(|v| v.trim().to_ascii_lowercase()) {
        Ok(v) if matches!(v.as_str(), "1" | "true" | "yes" | "on") => Ok(true),
        Ok(v) if matches!(v.as_str(), "0" | "false" | "no" | "off") => Ok(false),
        Ok(v) => bail!("{name} must be true or false, got `{v}`"),
        Err(_) => Ok(default),
    }
}
