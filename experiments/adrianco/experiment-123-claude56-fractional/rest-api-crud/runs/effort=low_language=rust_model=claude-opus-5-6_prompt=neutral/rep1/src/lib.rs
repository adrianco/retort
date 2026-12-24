//! REST API for managing a book collection, backed by SQLite.

pub mod db;
mod error;
mod handlers;
pub mod model;

use axum::{routing::get, Router};
use db::Db;

/// Build the application router on top of an open database.
pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route("/books", get(handlers::list).post(handlers::create))
        .route(
            "/books/{id}",
            get(handlers::get)
                .put(handlers::update)
                .delete(handlers::delete),
        )
        .fallback(handlers::not_found)
        .method_not_allowed_fallback(handlers::method_not_allowed)
        .with_state(db)
}
