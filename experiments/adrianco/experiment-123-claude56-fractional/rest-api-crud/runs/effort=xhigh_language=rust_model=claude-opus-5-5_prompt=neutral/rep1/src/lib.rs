//! Book collection REST API built on axum and SQLite.
//!
//! The router is exposed through [`app`] so it can be served by the binary or
//! driven directly in tests.

pub mod db;
pub mod error;
pub mod handlers;
pub mod models;
pub mod validation;

use axum::Router;
use axum::routing::get;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

pub use db::Db;

/// Shared state available to every handler.
#[derive(Clone)]
pub struct AppState {
    pub db: Db,
}

/// Build the application router on top of the given database.
pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route(
            "/books",
            get(handlers::list_books).post(handlers::create_book),
        )
        .route(
            "/books/{id}",
            get(handlers::get_book)
                .put(handlers::update_book)
                .patch(handlers::update_book)
                .delete(handlers::delete_book),
        )
        .fallback(handlers::not_found)
        .method_not_allowed_fallback(handlers::method_not_allowed)
        .layer(
            // Log one line per request (method, path, status, latency) at INFO.
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(AppState { db })
}
