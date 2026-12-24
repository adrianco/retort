//! A small REST API for managing a book collection, backed by SQLite.
//!
//! The router is built by [`app`], which takes a [`Db`] handle. The binary
//! (`src/main.rs`) wires it to a TCP listener; tests drive it in-process.

pub mod db;
pub mod error;
pub mod handlers;
pub mod models;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};

pub use db::Db;

/// Largest request body accepted (a book is a few hundred bytes).
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// Build the application router.
pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route(
            "/books",
            post(handlers::create_book).get(handlers::list_books),
        )
        .route(
            "/books/{id}",
            get(handlers::get_book)
                .put(handlers::update_book)
                .delete(handlers::delete_book),
        )
        .fallback(handlers::not_found)
        .method_not_allowed_fallback(handlers::method_not_allowed)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(db)
}
