use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::model::{Book, BookInput};
use crate::store::Store;

type ApiResult<T> = Result<T, ApiError>;
type IdParam = Result<Path<i64>, PathRejection>;
type BookBody = Result<Json<BookInput>, JsonRejection>;

/// Builds the application's routes on top of `store`.
pub fn router(store: Store) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .fallback(|| async {
            ApiError::BadRequest(StatusCode::NOT_FOUND, "no such endpoint".into())
        })
        .method_not_allowed_fallback(|| async {
            ApiError::BadRequest(StatusCode::METHOD_NOT_ALLOWED, "method not allowed".into())
        })
        .with_state(store)
}

/// Runs a blocking store operation without stalling the async executor.
async fn run<T: Send + 'static>(
    store: Store,
    op: impl FnOnce(&Store) -> rusqlite::Result<T> + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(move || op(&store))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .map_err(ApiError::from)
}

async fn health(State(store): State<Store>) -> (StatusCode, Json<Value>) {
    match run(store, Store::ping).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(e) => {
            eprintln!("health check failed: {e:?}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "unavailable" })),
            )
        }
    }
}

#[derive(Deserialize)]
struct ListParams {
    author: Option<String>,
}

async fn list_books(
    State(store): State<Store>,
    params: Result<Query<ListParams>, QueryRejection>,
) -> ApiResult<Json<Vec<Book>>> {
    let Query(params) = params?;
    // Stored authors are trimmed and never blank, so a blank filter means "no filter".
    let author = params
        .author
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty());
    let books = run(store, move |s| s.list(author.as_deref())).await?;
    Ok(Json(books))
}

async fn create_book(State(store): State<Store>, body: BookBody) -> ApiResult<impl IntoResponse> {
    let Json(input) = body?;
    let new = input.validate().map_err(ApiError::Validation)?;
    let book = run(store, move |s| s.create(&new)).await?;
    let location = format!("/books/{}", book.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(book),
    ))
}

async fn get_book(State(store): State<Store>, id: IdParam) -> ApiResult<Json<Book>> {
    let Path(id) = id?;
    run(store, move |s| s.get(id))
        .await?
        .map(Json)
        .ok_or(ApiError::BookNotFound(id))
}

async fn update_book(
    State(store): State<Store>,
    id: IdParam,
    body: BookBody,
) -> ApiResult<Json<Book>> {
    let Path(id) = id?;
    let Json(input) = body?;
    let new = input.validate().map_err(ApiError::Validation)?;
    run(store, move |s| s.update(id, &new))
        .await?
        .map(Json)
        .ok_or(ApiError::BookNotFound(id))
}

async fn delete_book(State(store): State<Store>, id: IdParam) -> ApiResult<StatusCode> {
    let Path(id) = id?;
    if run(store, move |s| s.delete(id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::BookNotFound(id))
    }
}
