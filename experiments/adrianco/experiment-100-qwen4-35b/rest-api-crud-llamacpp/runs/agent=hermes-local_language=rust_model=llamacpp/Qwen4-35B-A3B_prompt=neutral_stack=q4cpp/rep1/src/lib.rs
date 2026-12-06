//! book-api: a small REST service for managing a book collection.
//!
//! The crate is split into a library (so it can be exercised by integration
//! tests in-process) and a binary (`main.rs`) that boots the HTTP server.

pub mod db;
pub mod error;
pub mod handlers;
pub mod models;
pub mod validation;

use axum::Router;
use std::sync::Arc;

pub use db::BookRepo;

/// Shared application state handed to every request handler.
pub type AppState = Arc<BookRepo>;

/// Open (or create) the SQLite database at `db_path` and ensure the schema
/// exists. Pass `":memory:"` for an ephemeral, in-process database.
pub fn create_repo(db_path: &str) -> rusqlite::Result<BookRepo> {
    BookRepo::new(db_path)
}

/// Build the axum router wiring all routes to the given state.
pub fn app(state: AppState) -> Router {
    handlers::router(state)
}
