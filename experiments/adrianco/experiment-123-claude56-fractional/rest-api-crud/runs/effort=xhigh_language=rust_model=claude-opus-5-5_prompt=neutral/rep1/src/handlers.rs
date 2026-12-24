//! HTTP handlers.

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;
use crate::db::Db;
use crate::error::ApiError;
use crate::models::Book;
use crate::validation::{parse_book_patch, parse_new_book};

/// Run a blocking database operation on the blocking thread pool.
async fn with_db<T, F>(db: &Db, op: F) -> Result<T, ApiError>
where
    F: FnOnce(&Db) -> rusqlite::Result<T> + Send + 'static,
    T: Send + 'static,
{
    let db = db.clone();
    Ok(tokio::task::spawn_blocking(move || op(&db)).await??)
}

fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .map_err(|_| ApiError::BadRequest(format!("invalid book id '{raw}': must be an integer")))
}

fn book_not_found(id: i64) -> ApiError {
    ApiError::NotFound(format!("book {id} not found"))
}

/// `GET /health` — reports service and database health.
pub async fn health(State(state): State<AppState>) -> Response {
    match with_db(&state.db, |db| db.ping()).await {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "status": "ok", "database": "ok" })),
        )
            .into_response(),
        Err(err) => {
            tracing::error!(?err, "health check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "unavailable", "database": "error" })),
            )
                .into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    author: Option<String>,
}

/// `GET /books[?author=...]` — list all books, optionally filtered by author
/// (case-insensitive substring match).
pub async fn list_books(
    State(state): State<AppState>,
    params: Result<Query<ListParams>, QueryRejection>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let Query(params) = params.map_err(|err| ApiError::BadRequest(err.body_text()))?;
    let author = params
        .author
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty());
    let books = with_db(&state.db, move |db| db.list(author.as_deref())).await?;
    Ok(Json(books))
}

/// `POST /books` — create a book. Responds `201 Created` with a `Location` header.
pub async fn create_book(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<impl IntoResponse, ApiError> {
    let new_book = parse_new_book(&body)?;
    let book = with_db(&state.db, move |db| db.create(&new_book)).await?;
    let location = format!("/books/{}", book.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(book),
    ))
}

/// `GET /books/{id}` — fetch one book.
pub async fn get_book(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    with_db(&state.db, move |db| db.get(id))
        .await?
        .map(Json)
        .ok_or_else(|| book_not_found(id))
}

/// `PUT /books/{id}` (also `PATCH`) — update the fields present in the body.
pub async fn update_book(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    let patch = parse_book_patch(&body)?;
    with_db(&state.db, move |db| db.update(id, &patch))
        .await?
        .map(Json)
        .ok_or_else(|| book_not_found(id))
}

/// `DELETE /books/{id}` — delete a book. Responds `204 No Content`.
pub async fn delete_book(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(&id)?;
    if with_db(&state.db, move |db| db.delete(id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(book_not_found(id))
    }
}

/// Fallback for unknown routes.
pub async fn not_found() -> ApiError {
    ApiError::NotFound("resource not found".into())
}

/// Fallback for known routes called with an unsupported method.
pub async fn method_not_allowed() -> ApiError {
    ApiError::MethodNotAllowed
}
