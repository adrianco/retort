//! A REST API for managing a book collection, backed by SQLite.

pub mod db;
pub mod error;
pub mod model;

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

pub use db::Db;
use error::ApiError;
use model::{Book, BookInput, NewBook};

/// Builds the application router on top of the given database.
pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .fallback(|| async { ApiError::new(StatusCode::NOT_FOUND, "resource not found") })
        .method_not_allowed_fallback(|| async {
            ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "method not allowed")
        })
        .with_state(db)
}

type BookId = Result<Path<i64>, PathRejection>;
type BookBody = Result<Json<BookInput>, JsonRejection>;

fn parse_body(body: BookBody) -> Result<NewBook, ApiError> {
    let Json(input) = body?;
    input.validate().map_err(ApiError::bad_request)
}

async fn health(State(db): State<Db>) -> Result<Json<Value>, ApiError> {
    db.ping().await.map_err(|err| {
        eprintln!("health check failed: {}", err.0);
        ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
    })?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn create_book(State(db): State<Db>, body: BookBody) -> Result<impl IntoResponse, ApiError> {
    let book = db.create(parse_body(body)?).await?;
    let location = format!("/books/{}", book.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(book),
    ))
}

#[derive(Deserialize)]
struct ListParams {
    author: Option<String>,
}

async fn list_books(
    State(db): State<Db>,
    params: Result<Query<ListParams>, QueryRejection>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let Query(params) = params?;
    Ok(Json(db.list(params.author).await?))
}

async fn get_book(State(db): State<Db>, id: BookId) -> Result<Json<Book>, ApiError> {
    let Path(id) = id?;
    let book = db.get(id).await?.ok_or_else(ApiError::book_not_found)?;
    Ok(Json(book))
}

async fn update_book(
    State(db): State<Db>,
    id: BookId,
    body: BookBody,
) -> Result<Json<Book>, ApiError> {
    let Path(id) = id?;
    let book = db
        .update(id, parse_body(body)?)
        .await?
        .ok_or_else(ApiError::book_not_found)?;
    Ok(Json(book))
}

async fn delete_book(State(db): State<Db>, id: BookId) -> Result<StatusCode, ApiError> {
    let Path(id) = id?;
    if db.delete(id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::book_not_found())
    }
}
