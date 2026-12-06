//! HTTP handlers and routing for the book API.

use axum::body::{to_bytes, Body};
use axum::extract::{Path, Query, State};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::models::{Book, BookInput};
use crate::store;

#[derive(Clone)]
pub struct AppState {
    pub db: store::Db,
}

/// Build the full application router. Exposed as a library function so
/// integration tests can exercise every route in-process.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route(
            "/books",
            post(create_book).get(list_books),
        )
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

/// Upper bound for request bodies (1 MiB) — defensive against abuse.
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Parse the `{id}` path segment as an integer id, returning a JSON 400
/// (via AppError) for non-numeric input.
fn parse_id(raw: &str) -> Result<i64, AppError> {
    raw.parse::<i64>()
        .map_err(|_| AppError::bad_request("book id must be an integer"))
}

/// Read and deserialize a JSON request body, mapping every failure
/// (unreadable body, malformed JSON, type mismatch) to a 400 response.
async fn parse_json_body<T: serde::de::DeserializeOwned>(
    req: Request<Body>,
) -> Result<T, AppError> {
    let bytes = to_bytes(req.into_body(), MAX_BODY_BYTES)
        .await
        .map_err(|_| AppError::bad_request("could not read request body"))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| AppError::bad_request(format!("invalid JSON: {e}")))
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    /// Optional case-insensitive substring filter on the author field.
    pub author: Option<String>,
}

/// GET /health — liveness probe.
pub async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

/// POST /books — create a new book. Returns 201 and the stored book.
pub async fn create_book(
    State(state): State<AppState>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let input: BookInput = parse_json_body(req).await?;
    let validated = input.validate()?;
    let book: Book = store::create(&state.db, &validated)?;
    Ok((StatusCode::CREATED, Json(book)).into_response())
}

/// GET /books — list all books, optionally filtered with ?author=.
pub async fn list_books(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<impl IntoResponse, AppError> {
    let filter = params.author.as_deref();
    let books = store::list(&state.db, filter)?;
    Ok(Json(books))
}

/// GET /books/{id} — fetch one book. 404 if it does not exist.
pub async fn get_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_id(&raw_id)?;
    let book = store::get(&state.db, id)?;
    Ok(Json(book))
}

/// PUT /books/{id} — replace a book. 404 if it does not exist.
pub async fn update_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let id = parse_id(&raw_id)?;
    let input: BookInput = parse_json_body(req).await?;
    let validated = input.validate()?;
    let book = store::update(&state.db, id, &validated)?;
    Ok((StatusCode::OK, Json(book)).into_response())
}

/// DELETE /books/{id} — remove a book. 204 on success, 404 if missing.
pub async fn delete_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let id = parse_id(&raw_id)?;
    store::delete(&state.db, id)?;
    Ok(StatusCode::NO_CONTENT)
}
