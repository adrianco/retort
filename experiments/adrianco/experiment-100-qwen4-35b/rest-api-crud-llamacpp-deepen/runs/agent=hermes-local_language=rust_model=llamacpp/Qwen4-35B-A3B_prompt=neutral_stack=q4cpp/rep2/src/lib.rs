//! Book collection REST API (axum + rusqlite/SQLite).
//!
//! The crate is split into a library (models, storage, handlers, router)
//! plus a thin `main` binary so integration tests can drive the router
//! in-process.

pub mod error;
pub mod handlers;
pub mod models;
pub mod store;

pub use handlers::{app, AppState};
