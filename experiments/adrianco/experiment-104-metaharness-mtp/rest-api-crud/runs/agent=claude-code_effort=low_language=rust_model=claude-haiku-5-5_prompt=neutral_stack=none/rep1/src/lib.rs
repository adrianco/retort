//! HTTP layer for the books API.

pub mod book;
pub mod db;

use std::sync::{Arc, Mutex, MutexGuard};

use axum::{
    extract::{rejection::JsonRejection, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use book::{Book, BookInput};
use db::{DbError, Store};

type AppState = Arc<Mutex<Store>>;

/// Builds the router. Takes ownership of the store and shares it across handlers.
pub fn app(store: Store) -> Router {
    let state: AppState = Arc::new(Mutex::new(store));
    Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

/// Errors surfaced to clients as JSON `{"error": ...}` bodies.
#[derive(Debug)]
pub enum ApiError {
    BadRequest(Vec<String>),
    NotFound,
    Conflict(&'static str),
    Internal,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::BadRequest(details) => (
                StatusCode::BAD_REQUEST,
                json!({ "error": "validation failed", "details": details }),
            ),
            ApiError::NotFound => (StatusCode::NOT_FOUND, json!({ "error": "book not found" })),
            ApiError::Conflict(msg) => (StatusCode::CONFLICT, json!({ "error": msg })),
            ApiError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "error": "internal server error" }),
            ),
        };
        (status, Json(body)).into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::NotFound => ApiError::NotFound,
            DbError::Conflict => ApiError::Conflict("a book with this isbn already exists"),
            DbError::Sqlite(e) => {
                eprintln!("database error: {e}");
                ApiError::Internal
            }
        }
    }
}

fn lock(state: &AppState) -> MutexGuard<'_, Store> {
    // A poisoned lock only means another handler panicked; the connection is still usable.
    state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn parse_body(body: Result<Json<BookInput>, JsonRejection>) -> Result<BookInput, ApiError> {
    body.map(|Json(input)| input)
        .map_err(|e| ApiError::BadRequest(vec![e.body_text()]))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn create_book(
    State(state): State<AppState>,
    body: Result<Json<BookInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Book>), ApiError> {
    let new = parse_body(body)?
        .validate()
        .map_err(ApiError::BadRequest)?;
    let book = lock(&state).create(&new)?;
    Ok((StatusCode::CREATED, Json(book)))
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    author: Option<String>,
}

async fn list_books(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let author = query.author.as_deref().map(str::trim).filter(|a| !a.is_empty());
    let books = lock(&state).list(author)?;
    Ok(Json(books))
}

async fn get_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Book>, ApiError> {
    let book = lock(&state).get(id)?.ok_or(ApiError::NotFound)?;
    Ok(Json(book))
}

async fn update_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<Json<BookInput>, JsonRejection>,
) -> Result<Json<Book>, ApiError> {
    let new = parse_body(body)?
        .validate()
        .map_err(ApiError::BadRequest)?;
    let book = lock(&state).update(id, &new)?;
    Ok(Json(book))
}

async fn delete_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    lock(&state).delete(id)?;
    Ok(StatusCode::NO_CONTENT)
}
