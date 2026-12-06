use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use std::collections::HashMap;

use crate::models::{Book, CreateBookRequest, UpdateBookRequest};
use crate::errors::AppError;
use crate::db::DbPool;

pub fn create_router(pool: DbPool) -> Router {
    Router::new()
        .route("/health", get(health_check))
        .route("/books", post(create_book).get(list_books))
        .route("/books/{id}", get(get_book).put(update_book).delete(delete_book))
        .with_state(pool)
}

async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "healthy" }))
}

async fn create_book(
    State(pool): State<DbPool>,
    Json(req): Json<CreateBookRequest>,
) -> Result<(StatusCode, Json<Book>), AppError> {
    let title = req.title.as_deref().unwrap_or("").trim().to_string();
    let author = req.author.as_deref().unwrap_or("").trim().to_string();

    if title.is_empty() {
        return Err(AppError::ValidationError("title is required".to_string()));
    }
    if author.is_empty() {
        return Err(AppError::ValidationError("author is required".to_string()));
    }

    let year = req.year.unwrap_or(0);
    let isbn = req.isbn.as_deref().map(|s| s.trim());

    let book = sqlx::query_as!(
        Book,
        r#"
        INSERT INTO books (title, author, year, isbn)
        VALUES (?, ?, ?, ?)
        RETURNING id, title, author, year, isbn, created_at
        "#,
        title,
        author,
        year,
        isbn,
    )
    .fetch_one(&*pool)
    .await
    .map_err(|_| AppError::DatabaseError)?;

    Ok((StatusCode::CREATED, Json(book)))
}

async fn list_books(
    State(pool): State<DbPool>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Vec<Book>> {
    let author_filter = params.get("author").map(|s| s.as_str());

    let books = match author_filter {
        Some(author) => sqlx::query_as!(
            Book,
            r#"
            SELECT id, title, author, year, isbn, created_at
            FROM books
            WHERE author = ?
            "#,
            author,
        )
        .fetch_all(&*pool)
        .await,
        None => sqlx::query_as!(
            Book,
            r#"
            SELECT id, title, author, year, isbn, created_at
            FROM books
            "#,
        )
        .fetch_all(&*pool)
        .await,
    };

    match books {
        Ok(books) => Json(books),
        Err(_) => Json(Vec::new()),
    }
}

async fn get_book(
    State(pool): State<DbPool>,
    Path(id): Path<i64>,
) -> Result<Json<Book>, AppError> {
    let book = sqlx::query_as!(
        Book,
        r#"
        SELECT id, title, author, year, isbn, created_at
        FROM books
        WHERE id = ?
        "#,
        id,
    )
    .fetch_optional(&*pool)
    .await
    .map_err(|_| AppError::DatabaseError)?
    .ok_or(AppError::NotFound)?;

    Ok(Json(book))
}

async fn update_book(
    State(pool): State<DbPool>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateBookRequest>,
) -> Result<Json<Book>, AppError> {
    // Check if book exists and get current values
    let existing = sqlx::query_as!(
        Book,
        r#"
        SELECT id, title, author, year, isbn, created_at
        FROM books
        WHERE id = ?
        "#,
        id,
    )
    .fetch_optional(&*pool)
    .await
    .map_err(|_| AppError::DatabaseError)?
    .ok_or(AppError::NotFound)?;

    let title = req.title.as_deref().unwrap_or(&existing.title).trim().to_string();
    let author = req.author.as_deref().unwrap_or(&existing.author).trim().to_string();

    if title.is_empty() {
        return Err(AppError::ValidationError("title is required".to_string()));
    }
    if author.is_empty() {
        return Err(AppError::ValidationError("author is required".to_string()));
    }

    let year = req.year.unwrap_or(existing.year);
    let isbn = req.isbn.as_deref().map(|s| s.trim());

    let book = sqlx::query_as!(
        Book,
        r#"
        UPDATE books
        SET title = ?, author = ?, year = ?, isbn = ?
        WHERE id = ?
        RETURNING id, title, author, year, isbn, created_at
        "#,
        title,
        author,
        year,
        isbn,
        id,
    )
    .fetch_one(&*pool)
    .await
    .map_err(|_| AppError::DatabaseError)?;

    Ok(Json(book))
}

async fn delete_book(
    State(pool): State<DbPool>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, ()), AppError> {
    let result = sqlx::query!(
        r#"
        DELETE FROM books WHERE id = ?
        "#,
        id,
    )
    .execute(&*pool)
    .await
    .map_err(|_| AppError::DatabaseError)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    Ok((StatusCode::NO_CONTENT, ()))
}
