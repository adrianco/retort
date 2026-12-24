//! Book collection REST API built with axum + SQLite (rusqlite).

use std::sync::{Arc, Mutex};

use axum::{
    extract::{rejection::JsonRejection, rejection::PathRejection, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// A stored book.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// Payload accepted by POST and PUT.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// A validated payload ready to persist.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidBook {
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Validate input; returns a list of error messages on failure.
    pub fn validate(self) -> Result<ValidBook, Vec<String>> {
        let mut errors = Vec::new();
        let title = self.title.map(|s| s.trim().to_string()).unwrap_or_default();
        let author = self.author.map(|s| s.trim().to_string()).unwrap_or_default();
        if title.is_empty() {
            errors.push("title is required".to_string());
        }
        if author.is_empty() {
            errors.push("author is required".to_string());
        }
        if let Some(y) = self.year {
            if !(-9999..=9999).contains(&y) {
                errors.push("year must be between -9999 and 9999".to_string());
            }
        }
        let isbn = self
            .isbn
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref i) = isbn {
            let digits: String = i.chars().filter(|c| *c != '-' && *c != ' ').collect();
            let valid = (digits.len() == 10
                && digits[..9].chars().all(|c| c.is_ascii_digit())
                && digits[9..].chars().all(|c| c.is_ascii_digit() || c == 'X' || c == 'x'))
                || (digits.len() == 13 && digits.chars().all(|c| c.is_ascii_digit()));
            if !valid {
                errors.push("isbn must be a 10 or 13 digit ISBN".to_string());
            }
        }
        if errors.is_empty() {
            Ok(ValidBook { title, author, year: self.year, isbn })
        } else {
            Err(errors)
        }
    }
}

/// API error type rendered as a JSON body.
#[derive(Debug)]
pub enum ApiError {
    NotFound,
    BadRequest(String),
    Validation(Vec<String>),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::NotFound => (StatusCode::NOT_FOUND, json!({"error": "book not found"})),
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, json!({"error": m})),
            ApiError::Validation(errs) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({"error": "validation failed", "details": errs}),
            ),
            ApiError::Internal(m) => {
                eprintln!("internal error: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, json!({"error": "internal server error"}))
            }
        };
        (status, Json(body)).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        ApiError::Internal(e.to_string())
    }
}

/// SQLite-backed repository.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

fn row_to_book(row: &Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}

impl Db {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS books (
                id     INTEGER PRIMARY KEY AUTOINCREMENT,
                title  TEXT NOT NULL,
                author TEXT NOT NULL,
                year   INTEGER,
                isbn   TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);",
        )?;
        Ok(Db { conn: Arc::new(Mutex::new(conn)) })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn create(&self, b: &ValidBook) -> rusqlite::Result<Book> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![b.title, b.author, b.year, b.isbn],
        )?;
        let id = conn.last_insert_rowid();
        Ok(Book { id, title: b.title.clone(), author: b.author.clone(), year: b.year, isbn: b.isbn.clone() })
    }

    pub fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let conn = self.lock();
        let mut out = Vec::new();
        match author {
            Some(a) => {
                let mut stmt = conn.prepare(
                    "SELECT id, title, author, year, isbn FROM books
                     WHERE author = ?1 COLLATE NOCASE ORDER BY id",
                )?;
                for b in stmt.query_map([a], row_to_book)? {
                    out.push(b?);
                }
            }
            None => {
                let mut stmt =
                    conn.prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id")?;
                for b in stmt.query_map([], row_to_book)? {
                    out.push(b?);
                }
            }
        }
        Ok(out)
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Book>> {
        self.lock()
            .query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                [id],
                row_to_book,
            )
            .optional()
    }

    pub fn update(&self, id: i64, b: &ValidBook) -> rusqlite::Result<Option<Book>> {
        let n = self.lock().execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![b.title, b.author, b.year, b.isbn, id],
        )?;
        if n == 0 {
            return Ok(None);
        }
        Ok(Some(Book { id, title: b.title.clone(), author: b.author.clone(), year: b.year, isbn: b.isbn.clone() }))
    }

    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        Ok(self.lock().execute("DELETE FROM books WHERE id = ?1", [id])? > 0)
    }
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    pub author: Option<String>,
}

fn parse_body(body: Result<Json<BookInput>, JsonRejection>) -> Result<ValidBook, ApiError> {
    let Json(input) = body.map_err(|e| ApiError::BadRequest(format!("invalid JSON body: {}", e.body_text())))?;
    input.validate().map_err(ApiError::Validation)
}

fn parse_id(id: Result<Path<i64>, PathRejection>) -> Result<i64, ApiError> {
    id.map(|Path(id)| id)
        .map_err(|_| ApiError::BadRequest("id must be an integer".to_string()))
}

async fn health(State(db): State<Db>) -> Response {
    match db.lock().query_row("SELECT 1", [], |r| r.get::<_, i64>(0)) {
        Ok(_) => (StatusCode::OK, Json(json!({"status": "ok", "database": "ok"}))).into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "error", "database": "unavailable"})),
        )
            .into_response(),
    }
}

async fn create_book(
    State(db): State<Db>,
    body: Result<Json<BookInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Book>), ApiError> {
    let input = parse_body(body)?;
    Ok((StatusCode::CREATED, Json(db.create(&input)?)))
}

async fn list_books(
    State(db): State<Db>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<Book>>, ApiError> {
    let author = params.author.as_deref().map(str::trim).filter(|a| !a.is_empty());
    Ok(Json(db.list(author)?))
}

async fn get_book(
    State(db): State<Db>,
    id: Result<Path<i64>, PathRejection>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(id)?;
    db.get(id)?.map(Json).ok_or(ApiError::NotFound)
}

async fn update_book(
    State(db): State<Db>,
    id: Result<Path<i64>, PathRejection>,
    body: Result<Json<BookInput>, JsonRejection>,
) -> Result<Json<Book>, ApiError> {
    let id = parse_id(id)?;
    let input = parse_body(body)?;
    db.update(id, &input)?.map(Json).ok_or(ApiError::NotFound)
}

async fn delete_book(
    State(db): State<Db>,
    id: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(id)?;
    if db.delete(id)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}


/// Build the application router.
pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/books", get(list_books).post(create_book))
        .route("/books/{id}", get(get_book).put(update_book).delete(delete_book))
        .fallback(|| async { (StatusCode::NOT_FOUND, Json(json!({"error": "not found"}))) })
        .with_state(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: &str, author: &str) -> BookInput {
        BookInput { title: Some(title.into()), author: Some(author.into()), ..Default::default() }
    }

    #[test]
    fn validation_requires_title_and_author() {
        let errs = BookInput::default().validate().unwrap_err();
        assert!(errs.contains(&"title is required".to_string()));
        assert!(errs.contains(&"author is required".to_string()));
        let errs = input("   ", "Someone").validate().unwrap_err();
        assert_eq!(errs, vec!["title is required".to_string()]);
    }

    #[test]
    fn validation_checks_isbn() {
        let mut b = input("T", "A");
        b.isbn = Some("abc".into());
        assert!(b.clone().validate().is_err());
        b.isbn = Some("978-0-13-468599-1".into());
        assert!(b.clone().validate().is_ok());
        b.isbn = Some("0-306-40615-X".into());
        assert!(b.validate().is_ok());
    }

    #[test]
    fn db_crud_roundtrip() {
        let db = Db::in_memory().unwrap();
        let v = input("Dune", "Frank Herbert").validate().unwrap();
        let b = db.create(&v).unwrap();
        assert_eq!(db.get(b.id).unwrap(), Some(b.clone()));
        let v2 = input("Dune Messiah", "Frank Herbert").validate().unwrap();
        assert_eq!(db.update(b.id, &v2).unwrap().unwrap().title, "Dune Messiah");
        assert!(db.delete(b.id).unwrap());
        assert!(!db.delete(b.id).unwrap());
        assert_eq!(db.get(b.id).unwrap(), None);
    }
}
