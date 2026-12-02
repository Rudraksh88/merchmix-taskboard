//! TaskBoard API library crate.
//!
//! Layering: `routes` (HTTP handlers) -> `services` (business rules) -> `db` (SQL).
//! `main.rs` only wires configuration, infrastructure and the server together,
//! so integration tests can build the exact same router via [`app::build`].

pub mod app;
pub mod auth;
pub mod cache;
pub mod config;
pub mod db;
pub mod dto;
pub mod email;
pub mod error;
pub mod extract;
pub mod logging;
pub mod models;
pub mod openapi;
pub mod routes;
pub mod services;
pub mod state;

pub use app::build as build_app;
pub use state::AppState;
