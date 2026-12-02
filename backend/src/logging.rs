//! Tracing setup plus a column-aligned, colored request log for the terminal.
//!
//! `LOG_FORMAT=pretty` (default) prints one aligned row per request:
//!
//! ```text
//!  14:02:11.532 │ POST   │ /tasks                         │ 403 Forbidden     │    3.1 ms │   ·   │ jamesbond@example.com  #1f0c9a2e
//!               └─ forbidden: Only admins can create tasks
//! ```
//!
//! `LOG_FORMAT=json` emits the same fields as structured `tracing` events instead.
//! Colors follow `NO_COLOR` / `FORCE_COLOR` and are off when stdout is not a TTY.

use std::{
    io::{IsTerminal, Write},
    net::SocketAddr,
    sync::{Arc, LazyLock, OnceLock},
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode},
    middleware::Next,
    response::Response,
};
use chrono::{DateTime, Local, Utc};
use owo_colors::{OwoColorize, Style};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

use crate::{config::LogFormat, error::ErrorDetail, state::AppState};

/// Response header set by cached endpoints (`HIT` / `MISS`), shown in the CACHE column.
pub const CACHE_HEADER: &str = "x-cache";
pub const REQUEST_ID_HEADER: &str = "x-request-id";

static COLOR: LazyLock<bool> = LazyLock::new(|| {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    std::env::var_os("FORCE_COLOR").is_some() || std::io::stdout().is_terminal()
});

// Column widths of the request table.
const W_TIME: usize = 12;
const W_METHOD: usize = 6;
const W_PATH: usize = 30;
const W_STATUS: usize = 17;
const W_LATENCY: usize = 9;
const W_CACHE: usize = 5;

pub fn init_tracing(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tower_http=warn"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match format {
        LogFormat::Pretty => builder
            .compact()
            .with_target(false)
            .with_ansi(*COLOR)
            .init(),
        LogFormat::Json => builder
            .json()
            .flatten_event(true)
            .with_current_span(false)
            .init(),
    }
}

/// Per-request scratch space shared between the logger and handlers/extractors.
#[derive(Debug, Default)]
pub struct RequestContext {
    user: OnceLock<String>,
}

impl RequestContext {
    pub fn set_user(&self, email: &str) {
        let _ = self.user.set(email.to_owned());
    }

    pub fn user(&self) -> Option<&str> {
        self.user.get().map(String::as_str)
    }
}

struct Entry {
    method: Method,
    path: String,
    status: StatusCode,
    latency: Duration,
    cache: Option<String>,
    user: Option<String>,
    request_id: String,
    error: Option<ErrorDetail>,
}

/// Middleware: times the request, tags it with an id and prints one log row.
pub async fn request_logger(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let path = req
        .uri()
        .path_and_query()
        .map_or_else(|| req.uri().path().to_owned(), |pq| pq.as_str().to_owned());
    let request_id = Uuid::new_v4().simple().to_string()[..8].to_owned();
    let ctx = Arc::new(RequestContext::default());
    req.extensions_mut().insert(ctx.clone());

    let mut response = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(REQUEST_ID_HEADER, value);
    }

    let status = response.status();
    if is_noise(&path) && status.is_success() {
        return response;
    }

    let entry = Entry {
        method,
        path,
        status,
        latency: started.elapsed(),
        cache: response
            .headers()
            .get(CACHE_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        user: ctx.user().map(str::to_owned),
        request_id,
        error: response.extensions().get::<ErrorDetail>().cloned(),
    };
    match state.config.log_format {
        LogFormat::Pretty => print_row(&entry),
        LogFormat::Json => log_json(&entry),
    }
    response
}

/// Swagger UI static assets would drown out API traffic.
fn is_noise(path: &str) -> bool {
    (path.starts_with("/docs/") && path != "/docs/") || path == "/favicon.ico"
}

fn log_json(e: &Entry) {
    let latency_ms = e.latency.as_secs_f64() * 1000.0;
    let error_code = e.error.as_ref().map(|err| err.code.as_str());
    tracing::info!(
        target: "http",
        request_id = %e.request_id,
        method = %e.method,
        path = %e.path,
        status = e.status.as_u16(),
        latency_ms,
        cache = e.cache.as_deref(),
        user = e.user.as_deref(),
        error_code,
        "request"
    );
}

fn print_row(e: &Entry) {
    let sep = paint("│", Style::new().dimmed());
    let time = paint(
        &Local::now().format("%H:%M:%S%.3f").to_string(),
        Style::new().dimmed(),
    );
    let method = paint(
        &format!("{:<W_METHOD$}", e.method.as_str()),
        method_style(&e.method),
    );
    let path = paint(&fit(&e.path, W_PATH), Style::new().bold());
    let status = paint(
        &fit(&status_label(e.status), W_STATUS),
        status_style(e.status),
    );
    let latency = paint(
        &format!("{:>W_LATENCY$}", format_latency(e.latency)),
        latency_style(e.latency),
    );
    let cache = match e.cache.as_deref() {
        Some("HIT") => paint(" HIT ", Style::new().black().on_green().bold()),
        Some("MISS") => paint("MISS ", Style::new().yellow()),
        _ => paint(&format!("{:^W_CACHE$}", "·"), Style::new().dimmed()),
    };
    let user = match &e.user {
        Some(email) => paint(email, Style::new().cyan()),
        None => paint("anonymous", Style::new().dimmed()),
    };
    let request_id = paint(&format!("#{}", e.request_id), Style::new().dimmed());

    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        " {time} {sep} {method} {sep} {path} {sep} {status} {sep} {latency} {sep} {cache} {sep} {user}  {request_id}"
    );
    if let Some(err) = &e.error {
        let style = if e.status.is_server_error() {
            Style::new().red()
        } else {
            Style::new().yellow()
        };
        let indent = " ".repeat(W_TIME + 2);
        let branch = paint("└─", Style::new().dimmed());
        let _ = writeln!(
            out,
            "{indent}{branch} {}: {}",
            paint(&err.code, style.bold()),
            paint(&err.message, style)
        );
    }
}

fn print_table_header() {
    let style = Style::new().dimmed().bold();
    let cols = [
        ("TIME", W_TIME),
        ("METHOD", W_METHOD),
        ("PATH", W_PATH),
        ("STATUS", W_STATUS),
        ("LATENCY", W_LATENCY),
        ("CACHE", W_CACHE),
        ("USER", 24),
    ];
    let titles: Vec<String> = cols.iter().map(|(t, w)| format!("{t:<w$}")).collect();
    let rules: Vec<String> = cols.iter().map(|(_, w)| "─".repeat(*w)).collect();
    println!(" {}", paint(&titles.join(" │ "), style));
    println!(
        "{}",
        paint(&format!("─{}─", rules.join("─┼─")), Style::new().dimmed())
    );
}

/// Startup summary box followed by the request table header.
pub fn print_banner(state: &AppState, addr: SocketAddr) {
    let config = &state.config;
    let url = format!("http://{addr}");
    let rows = vec![
        ("listening", url.clone()),
        ("swagger", format!("{url}/docs")),
        ("database", redact_url(&config.database_url)),
        (
            "cache",
            format!(
                "{} · ttl {}s",
                state.cache.backend_name(),
                config.cache_ttl.as_secs()
            ),
        ),
        (
            "2fa",
            format!(
                "email code · ttl {}s · {} attempts",
                config.otp_ttl.as_secs(),
                config.otp_max_attempts
            ),
        ),
        (
            "dev routes",
            if config.dev_routes {
                "ON  /seed/users · /dev/reset · /dev/email-logs/latest".to_owned()
            } else {
                "off".to_owned()
            },
        ),
    ];

    if config.log_format == LogFormat::Json {
        tracing::info!(
            addr = %addr,
            cache = state.cache.backend_name(),
            dev_routes = config.dev_routes,
            "TaskBoard API listening"
        );
        return;
    }

    let title = format!("◆ TaskBoard API  v{}", env!("CARGO_PKG_VERSION"));
    print_box(&title, &rows, Style::new().cyan().bold());
    print_table_header();
}

/// Development "delivery" of a verification email: a boxed note in the server console.
pub fn print_dev_mail(
    format: LogFormat,
    to: &str,
    subject: &str,
    code: &str,
    expires_at: DateTime<Utc>,
) {
    if format == LogFormat::Json {
        tracing::info!(target: "dev_mail", to, subject, code, %expires_at, "verification email (dev outbox)");
        return;
    }
    let expires = expires_at
        .with_timezone(&Local)
        .format("%H:%M:%S")
        .to_string();
    let rows = vec![
        ("to", to.to_owned()),
        ("subject", subject.to_owned()),
        ("code", format!("{code}   (expires {expires}, single use)")),
    ];
    print_box(
        "dev mail · verification code",
        &rows,
        Style::new().magenta().bold(),
    );
}

fn print_box(title: &str, rows: &[(&str, String)], accent: Style) {
    let label_w = rows
        .iter()
        .map(|(l, _)| l.chars().count())
        .max()
        .unwrap_or(0);
    let inner = rows
        .iter()
        .map(|(_, v)| label_w + 2 + v.chars().count())
        .chain([title.chars().count() + 2])
        .max()
        .unwrap_or(0)
        + 2;
    let border = |s: &str| paint(s, accent);

    let mut out = std::io::stdout().lock();
    let title_fill = "─".repeat(inner.saturating_sub(title.chars().count() + 2));
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        " {}{}{}",
        border("╭─ "),
        paint(title, accent),
        border(&format!(" {title_fill}╮"))
    );
    for (label, value) in rows {
        let pad = inner - 2 - label_w - 2 - value.chars().count();
        let _ = writeln!(
            out,
            " {}  {}  {}{} {}",
            border("│"),
            paint(&format!("{label:<label_w$}"), Style::new().dimmed()),
            paint(value, Style::new().bold()),
            " ".repeat(pad),
            border("│"),
        );
    }
    let _ = writeln!(out, " {}", border(&format!("╰{}╯", "─".repeat(inner + 1))));
    let _ = writeln!(out);
}

fn paint(text: &str, style: Style) -> String {
    if *COLOR {
        text.style(style).to_string()
    } else {
        text.to_owned()
    }
}

/// Pads or truncates (with an ellipsis) to exactly `width` characters.
fn fit(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len <= width {
        format!("{text:<width$}")
    } else {
        let mut cut: String = text.chars().take(width - 1).collect();
        cut.push('…');
        cut
    }
}

fn status_label(status: StatusCode) -> String {
    let reason = match status.as_u16() {
        422 => "Unprocessable",
        500 => "Server Error",
        _ => status.canonical_reason().unwrap_or(""),
    };
    format!("{} {reason}", status.as_u16())
}

fn method_style(method: &Method) -> Style {
    let base = Style::new().bold();
    match *method {
        Method::GET => base.green(),
        Method::POST => base.blue(),
        Method::PATCH | Method::PUT => base.yellow(),
        Method::DELETE => base.red(),
        _ => base.magenta(),
    }
}

fn status_style(status: StatusCode) -> Style {
    match status.as_u16() {
        200..=299 => Style::new().green().bold(),
        300..=399 => Style::new().cyan(),
        400..=499 => Style::new().yellow().bold(),
        _ => Style::new().red().bold(),
    }
}

fn latency_style(latency: Duration) -> Style {
    match latency.as_millis() {
        0..50 => Style::new().green(),
        50..250 => Style::new().yellow(),
        _ => Style::new().red().bold(),
    }
}

fn format_latency(latency: Duration) -> String {
    let ms = latency.as_secs_f64() * 1000.0;
    if ms < 10.0 {
        format!("{ms:.2} ms")
    } else if ms < 1000.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{:.2} s", ms / 1000.0)
    }
}

/// Hides the password in a connection URL: `postgres://user:***@host/db`.
pub fn redact_url(url: &str) -> String {
    let Some(scheme_end) = url.find("://").map(|i| i + 3) else {
        return url.to_owned();
    };
    let Some(at) = url[scheme_end..].find('@').map(|i| i + scheme_end) else {
        return url.to_owned();
    };
    match url[scheme_end..at].find(':') {
        Some(colon) => format!("{}:***{}", &url[..scheme_end + colon], &url[at..]),
        None => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_password_only() {
        assert_eq!(
            redact_url("postgres://bob:hunter2@db:5432/app"),
            "postgres://bob:***@db:5432/app"
        );
        assert_eq!(redact_url("postgres://bob@db/app"), "postgres://bob@db/app");
        assert_eq!(
            redact_url("redis://127.0.0.1:6379"),
            "redis://127.0.0.1:6379"
        );
    }

    #[test]
    fn fit_pads_and_truncates() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abcdef", 4).chars().count(), 4);
    }

    #[test]
    fn latency_formats_by_magnitude() {
        assert_eq!(format_latency(Duration::from_micros(1500)), "1.50 ms");
        assert_eq!(format_latency(Duration::from_millis(42)), "42.0 ms");
        assert_eq!(format_latency(Duration::from_millis(1500)), "1.50 s");
    }
}
