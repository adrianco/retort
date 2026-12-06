//! Book API library: exposes the router and shared state.

pub mod db;
pub mod handlers;
pub mod models;

use axum::routing::{delete, get, post, put};
use axum::Router;

use crate::db::Database;
use crate::handlers::AppState;

/// Build the fully-wired axum Router with all routes.
pub fn create_app(state: AppState) -> Router {
    Router::new()
        .route(
            "/books",
            get(handlers::list_books).post(handlers::create_book),
        )
        .route(
            "/books/{id}",
            get(handlers::get_book).put(handlers::update_book).delete(handlers::delete_book),
        )
        .route("/health", get(handlers::health_check))
        .with_state(state)
}

/// Convenience: build the default app state from an environment-configurable
/// database path.
pub fn app_from_env() -> Router {
    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".to_string());
    let db = Database::new(&db_path).expect("failed to initialize database");
    create_app(AppState {
        db: std::sync::Arc::new(db),
    })
}