//! HTTP handlers. Each one is a thin layer: parse -> validate -> call `Db` -> JSON.

use axum::{
    Json,
    body::Bytes,
    extract::{
        Path, Query, State,
        rejection::{BytesRejection, QueryRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::db::Db;
use crate::error::ApiError;
use crate::models::{Book, BookInput};

/// Convert a body-extraction failure into our JSON error shape.
fn body_error(rejection: BytesRejection) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::PayloadTooLarge
    } else {
        ApiError::BadRequest("could not read request body".to_string())
    }
}

/// `{id}` must be a positive integer; anything else is a client error.
fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| ApiError::BadRequest(format!("invalid book id: {raw:?}")))
}

fn book_not_found(id: i64) -> ApiError {
    ApiError::NotFound(format!("book {id} not found"))
}

/// `GET /health` — liveness plus a database round-trip.
pub async fn health(State(db): State<Db>) -> Response {
    match db.ping().await {
        Ok(()) => Json(json!({ "status": "ok" })).into_response(),
        Err(err) => {
            eprintln!("health check failed: {err}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "unavailable" })),
            )
                .into_response()
        }
    }
}

/// `POST /books` — 201 with the created book and a `Location` header.
pub async fn create_book(
    State(db): State<Db>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let input = BookInput::from_json(&body.map_err(body_error)?)?;
    let book = db.insert(input).await?;
    let location =
        HeaderValue::from_str(&format!("/books/{}", book.id)).map_err(|_| ApiError::Internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(book),
    )
        .into_response())
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    author: Option<String>,
}

/// `GET /books[?author=NAME]` — a JSON array ordered by id.
pub async fn list_books(
    State(db): State<Db>,
    params: Result<Query<ListParams>, QueryRejection>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let Query(params) = params.map_err(|e| ApiError::BadRequest(e.body_text()))?;
    // A blank filter means "no filter".
    let author = params
        .author
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());
    Ok(Json(db.list(author).await?))
}

/// `GET /books/{id}`
pub async fn get_book(
    State(db): State<Db>,
    Path(id): Path<String>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    db.get(id)
        .await?
        .map(Json)
        .ok_or_else(|| book_not_found(id))
}

/// `PUT /books/{id}` — full replacement; the body is validated like `POST`.
pub async fn update_book(
    State(db): State<Db>,
    Path(id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(&id)?;
    let input = BookInput::from_json(&body.map_err(body_error)?)?;
    db.update(id, input)
        .await?
        .map(Json)
        .ok_or_else(|| book_not_found(id))
}

/// `DELETE /books/{id}` — 204 with no body.
pub async fn delete_book(
    State(db): State<Db>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(&id)?;
    if db.delete(id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(book_not_found(id))
    }
}

/// Fallback for unknown routes.
pub async fn not_found() -> ApiError {
    ApiError::NotFound("route not found".to_string())
}

/// Fallback for known routes called with an unsupported method.
pub async fn method_not_allowed() -> ApiError {
    ApiError::MethodNotAllowed
}
