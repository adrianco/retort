//! HTTP request handlers for the Book API.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::db::Database;
use crate::models::{Book, BookInput, ErrorResponse, ListQuery, MessageResponse};

/// Shared application state.
#[derive(Clone)]
pub struct AppState {
    pub db: std::sync::Arc<Database>,
}

/// POST /books — create a new book.
pub async fn create_book(
    State(state): State<AppState>,
    Json(input): Json<BookInput>,
) -> Response {
    let input = match input.validate() {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse::new(e)),
            )
                .into_response();
        }
    };

    match state.db.create(&input) {
        Ok(book) => (StatusCode::CREATED, Json(book)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse::new(format!("database error: {}", e))),
        )
            .into_response(),
    }
}

/// GET /books — list all books, optionally filtered by author.
pub async fn list_books(
    State(state): State<AppState>,
    Query(params): Query<ListQuery>,
) -> Response {
    let filter = params.author.as_deref();

    match state.db.list(filter) {
        Ok(books) => (StatusCode::OK, Json(books)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse::new(format!("database error: {}", e))),
        )
            .into_response(),
    }
}

/// GET /books/{id} — fetch a single book by id.
pub async fn get_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Response {
    match state.db.get(id) {
        Some(book) => (StatusCode::OK, Json(book)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse::new("book not found")),
        )
            .into_response(),
    }
}

/// PUT /books/{id} — update an existing book.
pub async fn update_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<BookInput>,
) -> Response {
    let input = match input.validate() {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse::new(e)),
            )
                .into_response();
        }
    };

    match state.db.update(id, &input) {
        Ok(Some(book)) => (StatusCode::OK, Json(book)).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse::new("book not found")),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse::new(format!("database error: {}", e))),
        )
            .into_response(),
    }
}

/// DELETE /books/{id} — delete a book.
pub async fn delete_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Response {
    match state.db.delete(id) {
        Ok(true) => (
            StatusCode::OK,
            Json(MessageResponse {
                message: "book deleted successfully".to_string(),
            }),
        )
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse::new("book not found")),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse::new(format!("database error: {}", e))),
        )
            .into_response(),
    }
}

/// GET /health — health check.
pub async fn health_check() -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({ "status": "ok" })),
    )
        .into_response()
}