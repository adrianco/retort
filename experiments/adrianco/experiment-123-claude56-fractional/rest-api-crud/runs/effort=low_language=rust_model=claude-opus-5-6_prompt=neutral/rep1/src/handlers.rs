use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection, QueryRejection},
        Path, Query, State,
    },
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    db::Db,
    error::ApiError,
    model::{Book, BookInput, NewBook},
};

type Result<T> = std::result::Result<T, ApiError>;
type IdPath = std::result::Result<Path<i64>, PathRejection>;
type Body = std::result::Result<Json<BookInput>, JsonRejection>;

#[derive(Deserialize)]
pub struct ListParams {
    author: Option<String>,
}

/// Run a blocking database call off the async worker threads.
async fn run<T: Send + 'static>(
    db: Db,
    f: impl FnOnce(&Db) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || f(&db))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)
}

fn parse(body: Body) -> Result<NewBook> {
    let Json(input) = body?;
    input
        .validate()
        .map_err(|msg| ApiError::new(StatusCode::BAD_REQUEST, msg))
}

pub async fn health(State(db): State<Db>) -> Result<Json<Value>> {
    run(db, Db::ping).await?;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn create(State(db): State<Db>, body: Body) -> Result<impl IntoResponse> {
    let new = parse(body)?;
    let book = run(db, move |db| db.create(&new)).await?;
    let location = [(header::LOCATION, format!("/books/{}", book.id))];
    Ok((StatusCode::CREATED, location, Json(book)))
}

pub async fn list(
    State(db): State<Db>,
    params: std::result::Result<Query<ListParams>, QueryRejection>,
) -> Result<Json<Vec<Book>>> {
    let Query(ListParams { author }) = params?;
    // Stored authors are trimmed, so trim here too; a blank filter means no filter.
    let author = author
        .map(|a| a.trim().to_owned())
        .filter(|a| !a.is_empty());
    Ok(Json(run(db, move |db| db.list(author.as_deref())).await?))
}

pub async fn get(State(db): State<Db>, id: IdPath) -> Result<Json<Book>> {
    let Path(id) = id?;
    run(db, move |db| db.get(id))
        .await?
        .map(Json)
        .ok_or_else(ApiError::book_not_found)
}

pub async fn update(State(db): State<Db>, id: IdPath, body: Body) -> Result<Json<Book>> {
    let Path(id) = id?;
    let new = parse(body)?;
    run(db, move |db| db.update(id, &new))
        .await?
        .map(Json)
        .ok_or_else(ApiError::book_not_found)
}

pub async fn delete(State(db): State<Db>, id: IdPath) -> Result<StatusCode> {
    let Path(id) = id?;
    if run(db, move |db| db.delete(id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::book_not_found())
    }
}

pub async fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "resource not found")
}

pub async fn method_not_allowed() -> ApiError {
    ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "method not allowed")
}
