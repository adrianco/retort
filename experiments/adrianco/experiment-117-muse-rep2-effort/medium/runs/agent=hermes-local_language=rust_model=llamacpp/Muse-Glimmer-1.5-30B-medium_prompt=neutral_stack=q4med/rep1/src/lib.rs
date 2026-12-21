use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBook {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

// PUT is a full update: same shape as create, title/author required.
pub type UpdateBook = CreateBook;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub author: Option<String>,
}

pub struct AppState {
    pub db: Mutex<Connection>,
}

pub fn init_db(conn: &Connection) {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT
        );",
    )
    .expect("failed to create books table");
}

pub fn create_app(db_path: &str) -> Router {
    let conn = Connection::open(db_path).expect("failed to open SQLite database");
    init_db(&conn);
    let state = std::sync::Arc::new(AppState {
        db: Mutex::new(conn),
    });
    Router::new()
        .route("/health", get(health))
        .route("/books", post(create_book).get(list_books))
        .route(
            "/books/:id",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

fn api_error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": message.into() }))).into_response()
}

fn validate(input: &CreateBook) -> Result<(String, String), Response> {
    let title = match &input.title {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => return Err(api_error(StatusCode::BAD_REQUEST, "title is required")),
    };
    let author = match &input.author {
        Some(a) if !a.trim().is_empty() => a.trim().to_string(),
        _ => return Err(api_error(StatusCode::BAD_REQUEST, "author is required")),
    };
    if let Some(year) = input.year {
        if !(0..=2100).contains(&year) {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "year must be between 0 and 2100",
            ));
        }
    }
    if let Some(isbn) = &input.isbn {
        if isbn.trim().is_empty() {
            return Err(api_error(StatusCode::BAD_REQUEST, "isbn must not be empty"));
        }
    }
    Ok((title, author))
}

fn row_to_book(row: &rusqlite::Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}

async fn create_book(
    State(state): State<std::sync::Arc<AppState>>,
    Json(input): Json<CreateBook>,
) -> Response {
    let (title, author) = match validate(&input) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let conn = state.db.lock().expect("db lock poisoned");
    let result = conn.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
        params![title, author, input.year, input.isbn],
    );
    match result {
        Ok(_) => {
            let id = conn.last_insert_rowid();
            let book = Book {
                id,
                title,
                author,
                year: input.year,
                isbn: input.isbn,
            };
            (StatusCode::CREATED, Json(book)).into_response()
        }
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

fn query_books(conn: &Connection, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
    if let Some(author) = author {
        let mut stmt = conn.prepare(
            "SELECT id, title, author, year, isbn FROM books WHERE author = ?1 COLLATE NOCASE ORDER BY id",
        )?;
        let rows = stmt.query_map(params![author], row_to_book)?;
        rows.collect()
    } else {
        let mut stmt =
            conn.prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id")?;
        let rows = stmt.query_map([], row_to_book)?;
        rows.collect()
    }
}

async fn list_books(
    State(state): State<std::sync::Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> Response {
    let conn = state.db.lock().expect("db lock poisoned");
    let author = query.author.as_deref().filter(|a| !a.trim().is_empty());
    match query_books(&conn, author) {
        Ok(books) => Json(books).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_book(State(state): State<std::sync::Arc<AppState>>, Path(id): Path<i64>) -> Response {
    let conn = state.db.lock().expect("db lock poisoned");
    let book = conn
        .query_row(
            "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
            params![id],
            row_to_book,
        )
        .optional()
        .map_err(|e| e.to_string());
    match book {
        Ok(Some(book)) => Json(book).into_response(),
        Ok(None) => api_error(StatusCode::NOT_FOUND, "book not found"),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn update_book(
    State(state): State<std::sync::Arc<AppState>>,
    Path(id): Path<i64>,
    Json(input): Json<UpdateBook>,
) -> Response {
    let (title, author) = match validate(&input) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let conn = state.db.lock().expect("db lock poisoned");
    let result = conn.execute(
        "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
        params![title, author, input.year, input.isbn, id],
    );
    match result {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "book not found"),
        Ok(_) => {
            let book = conn
                .query_row(
                    "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                    params![id],
                    row_to_book,
                )
                .optional()
                .map_err(|e| e.to_string());
            match book {
                Ok(Some(book)) => Json(book).into_response(),
                _ => api_error(StatusCode::NOT_FOUND, "book not found"),
            }
        }
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn delete_book(
    State(state): State<std::sync::Arc<AppState>>,
    Path(id): Path<i64>,
) -> Response {
    let conn = state.db.lock().expect("db lock poisoned");
    match conn.execute("DELETE FROM books WHERE id = ?1", params![id]) {
        Ok(0) => api_error(StatusCode::NOT_FOUND, "book not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

trait Optional {
    fn optional(self) -> rusqlite::Result<Option<Book>>;
}
impl Optional for rusqlite::Result<Book> {
    fn optional(self) -> rusqlite::Result<Option<Book>> {
        match self {
            Ok(b) => Ok(Some(b)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }
}
