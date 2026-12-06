//! HTTP request handlers and router construction.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::error::ApiError;
use crate::models::BookInput;
use crate::validation::validate_and_build;
use crate::AppState;

/// Query parameters accepted by `GET /books`.
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    /// Optional case-insensitive author substring filter.
    pub author: Option<String>,
}

/// Build the router with all API routes.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/books", post(create_book).get(list_books))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

/// `GET /health` — liveness probe.
pub async fn health() -> Response {
    (StatusCode::OK, Json(json!({ "status": "ok" }))).into_response()
}

/// `POST /books` — create a new book.
pub async fn create_book(
    State(repo): State<AppState>,
    Json(input): Json<BookInput>,
) -> Result<Response, ApiError> {
    let book = validate_and_build(input)?;
    let created = repo.create(&book).await?;
    Ok((StatusCode::CREATED, Json(created)).into_response())
}

/// `GET /books` — list books, optionally filtered by `?author=`.
pub async fn list_books(
    State(repo): State<AppState>,
    Query(params): Query<ListQuery>,
) -> Result<Response, ApiError> {
    let books = repo.list(params.author.as_deref()).await?;
    Ok((StatusCode::OK, Json(books)).into_response())
}

/// `GET /books/{id}` — fetch a single book.
pub async fn get_book(
    State(repo): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, ApiError> {
    match repo.get(id).await? {
        Some(book) => Ok((StatusCode::OK, Json(book)).into_response()),
        None => Err(ApiError::NotFound(format!("book {id} not found"))),
    }
}

/// `PUT /books/{id}` — update a book.
pub async fn update_book(
    State(repo): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<BookInput>,
) -> Result<Response, ApiError> {
    let book = validate_and_build(input)?;
    match repo.update(id, &book).await? {
        Some(updated) => Ok((StatusCode::OK, Json(updated)).into_response()),
        None => Err(ApiError::NotFound(format!("book {id} not found"))),
    }
}

/// `DELETE /books/{id}` — delete a book.
pub async fn delete_book(
    State(repo): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, ApiError> {
    match repo.delete(id).await? {
        true => Ok(StatusCode::NO_CONTENT.into_response()),
        false => Err(ApiError::NotFound(format!("book {id} not found"))),
    }
}
