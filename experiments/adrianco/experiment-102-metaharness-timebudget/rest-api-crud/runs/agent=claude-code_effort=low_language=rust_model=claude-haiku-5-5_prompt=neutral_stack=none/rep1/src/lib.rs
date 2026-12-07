//! REST API for managing a book collection, backed by SQLite.

pub mod book;
pub mod db;
pub mod error;

use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};

use book::{Book, BookInput, ValidBook, validate};
use db::Store;
use error::AppError;

#[derive(Clone)]
pub struct AppState {
    store: Arc<Mutex<Store>>,
}

impl AppState {
    /// Runs a database operation under the lock, mapping errors to `AppError`.
    fn with_store<T>(
        &self,
        op: impl FnOnce(&Store) -> rusqlite::Result<T>,
    ) -> Result<T, AppError> {
        let guard = self.store.lock().map_err(|_| AppError::Internal)?;
        Ok(op(&guard)?)
    }
}

/// Builds the router with the given store.
pub fn app(store: Store) -> Router {
    let state = AppState {
        store: Arc::new(Mutex::new(store)),
    };
    Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

#[derive(Deserialize)]
struct ListQuery {
    author: Option<String>,
}

async fn list_books(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Book>>, AppError> {
    let author = query
        .author
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty());
    let books = state.with_store(|s| s.list(author))?;
    Ok(Json(books))
}

async fn create_book(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let new_book = parse_body(&body)?;
    let book = state.with_store(|s| s.insert(&new_book))?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/books/{}", book.id))],
        Json(book),
    )
        .into_response())
}

async fn get_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<Book>, AppError> {
    let id = parse_id(&raw_id)?;
    let book = state.with_store(|s| s.get(id))?.ok_or(AppError::NotFound)?;
    Ok(Json(book))
}

async fn update_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    body: Bytes,
) -> Result<Json<Book>, AppError> {
    let id = parse_id(&raw_id)?;
    let new_book = parse_body(&body)?;
    let book = state
        .with_store(|s| s.update(id, &new_book))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(book))
}

async fn delete_book(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let id = parse_id(&raw_id)?;
    if state.with_store(|s| s.delete(id))? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

fn parse_id(raw: &str) -> Result<i64, AppError> {
    raw.parse()
        .map_err(|_| AppError::BadRequest(format!("invalid book id: {raw}")))
}

fn parse_body(body: &[u8]) -> Result<ValidBook, AppError> {
    let input: BookInput = serde_json::from_slice(body)
        .map_err(|e| AppError::BadRequest(format!("invalid JSON body: {e}")))?;
    validate(input).map_err(AppError::Validation)
}
