//! REST API for managing a book collection.

mod db;
mod error;
mod models;

use std::sync::{Arc, Mutex, PoisonError};

use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection, QueryRejection},
        Path, Query, State,
    },
    http::{header, StatusCode},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use rusqlite::Connection;
use serde::Deserialize;

use error::ApiError;
use models::{Book, BookInput};

type Db = Arc<Mutex<Connection>>;
type IdPath = Result<Path<i64>, PathRejection>;
type BookBody = Result<Json<BookInput>, JsonRejection>;

const BOOK_NOT_FOUND: ApiError = ApiError::NotFound("book not found");

/// Creates the schema if needed and builds the application router.
pub fn app(conn: Connection) -> rusqlite::Result<Router> {
    db::init(&conn)?;
    Ok(Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .fallback(|| async { ApiError::NotFound("route not found") })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .with_state(Arc::new(Mutex::new(conn))))
}

/// Runs blocking SQLite work off the async worker threads.
async fn with_db<T, F>(db: Db, f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        // Each operation is a single statement, so a poisoned lock cannot
        // leave a partial write behind.
        let conn = db.lock().unwrap_or_else(PoisonError::into_inner);
        f(&conn)
    })
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .map_err(ApiError::from)
}

async fn health(State(db): State<Db>) -> Result<impl IntoResponse, ApiError> {
    with_db(db, |c| c.query_row("SELECT 1", [], |_| Ok(()))).await?;
    Ok(Json(serde_json::json!({ "status": "ok" })))
}

async fn create_book(State(db): State<Db>, body: BookBody) -> Result<impl IntoResponse, ApiError> {
    let new = body?.0.validate()?;
    let book = with_db(db, move |c| db::insert(c, new)).await?;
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
    let author = params?.0.author;
    let books = with_db(db, move |c| db::list(c, author.as_deref())).await?;
    Ok(Json(books))
}

async fn get_book(State(db): State<Db>, id: IdPath) -> Result<Json<Book>, ApiError> {
    let Path(id) = id?;
    let book = with_db(db, move |c| db::get(c, id)).await?;
    book.map(Json).ok_or(BOOK_NOT_FOUND)
}

/// Replaces the whole book: omitted optional fields are cleared.
async fn update_book(
    State(db): State<Db>,
    id: IdPath,
    body: BookBody,
) -> Result<Json<Book>, ApiError> {
    let Path(id) = id?;
    let new = body?.0.validate()?;
    let book = with_db(db, move |c| db::update(c, id, new)).await?;
    book.map(Json).ok_or(BOOK_NOT_FOUND)
}

async fn delete_book(State(db): State<Db>, id: IdPath) -> Result<StatusCode, ApiError> {
    let Path(id) = id?;
    if with_db(db, move |c| db::delete(c, id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(BOOK_NOT_FOUND)
    }
}
