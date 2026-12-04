//! HTTP layer for the book collection API.

pub mod db;
pub mod model;

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use db::Store;
use model::{Book, BookPayload, ValidationErrors};

pub type AppState = Arc<Store>;

/// Builds the router with all routes bound to `store`.
pub fn app(store: Store) -> Router {
    let state: AppState = Arc::new(store);
    Router::new()
        .route("/health", get(health))
        .route("/books", post(create_book).get(list_books))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

/// Errors returned to clients as JSON `{"error": ...}` bodies.
#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Validation(Vec<String>),
    NotFound,
    Internal,
}

impl From<ValidationErrors> for ApiError {
    fn from(e: ValidationErrors) -> Self {
        ApiError::Validation(e.0)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("database error: {e}");
        ApiError::Internal
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, json!({ "error": msg })),
            ApiError::Validation(details) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "error": "validation failed", "details": details }),
            ),
            ApiError::NotFound => (StatusCode::NOT_FOUND, json!({ "error": "book not found" })),
            ApiError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "error": "internal server error" }),
            ),
        };
        (status, Json(body)).into_response()
    }
}

fn parse_body(body: &[u8]) -> Result<BookPayload, ApiError> {
    serde_json::from_slice(body)
        .map_err(|e| ApiError::BadRequest(format!("invalid JSON body: {e}")))
}

fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse()
        .map_err(|_| ApiError::BadRequest("id must be an integer".to_string()))
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub author: Option<String>,
}

async fn health(State(store): State<AppState>) -> (StatusCode, Json<Value>) {
    match store.ping() {
        Ok(()) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "unavailable" })),
        ),
    }
}

async fn create_book(
    State(store): State<AppState>,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<Book>), ApiError> {
    let new_book = parse_body(&body)?.validate()?;
    let book = store.insert(&new_book)?;
    Ok((StatusCode::CREATED, Json(book)))
}

async fn list_books(
    State(store): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let author = query
        .author
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty());
    Ok(Json(store.list(author)?))
}

async fn get_book(
    State(store): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    store.get(id)?.map(Json).ok_or(ApiError::NotFound)
}

async fn update_book(
    State(store): State<AppState>,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    let new_book = parse_body(&body)?.validate()?;
    store.update(id, &new_book)?.map(Json).ok_or(ApiError::NotFound)
}

async fn delete_book(
    State(store): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(&id)?;
    if store.delete(id)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}
