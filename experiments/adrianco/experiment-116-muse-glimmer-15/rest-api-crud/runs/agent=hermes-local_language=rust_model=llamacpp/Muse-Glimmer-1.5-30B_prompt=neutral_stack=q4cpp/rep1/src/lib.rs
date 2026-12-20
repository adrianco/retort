use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub author: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
}

fn error_response(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

fn validate(input: &BookInput) -> Result<(String, String), String> {
    let title = input.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        return Err("title is required".to_string());
    }
    let author = input.author.as_deref().unwrap_or("").trim().to_string();
    if author.is_empty() {
        return Err("author is required".to_string());
    }
    if let Some(year) = input.year {
        if !(0..=9999).contains(&year) {
            return Err("year must be between 0 and 9999".to_string());
        }
    }
    Ok((title, author))
}

fn row_to_book(row: &rusqlite::Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}

const COLS: &str = "id, title, author, year, isbn";

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn create_book(
    State(state): State<AppState>,
    Json(input): Json<BookInput>,
) -> Response {
    let (title, author) = match validate(&input) {
        Ok(v) => v,
        Err(msg) => return error_response(StatusCode::BAD_REQUEST, &msg),
    };
    let isbn = input.isbn.and_then(|s| {
        let t = s.trim();
        if t.is_empty() { None } else { Some(t.to_string()) }
    });
    let db = state.db.lock().unwrap();
    let result = db.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
        params![title, author, input.year, isbn],
    );
    match result {
        Ok(_) => {
            let id = db.last_insert_rowid();
            let book = Book { id, title, author, year: input.year, isbn };
            (StatusCode::CREATED, Json(book)).into_response()
        }
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn list_books(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Response {
    let db = state.db.lock().unwrap();
    let result: Result<Vec<Book>, rusqlite::Error> = (|| {
        if let Some(author) = query.author.filter(|a| !a.trim().is_empty()) {
            let pattern = format!("%{}%", author.trim());
            let mut stmt = db.prepare(&format!(
                "SELECT {COLS} FROM books WHERE LOWER(author) LIKE LOWER(?1) ORDER BY id"
            ))?;
            let rows = stmt.query_map(params![pattern], row_to_book)?;
            rows.collect()
        } else {
            let mut stmt = db.prepare(&format!("SELECT {COLS} FROM books ORDER BY id"))?;
            let rows = stmt.query_map([], row_to_book)?;
            rows.collect()
        }
    })();
    match result {
        Ok(books) => Json(books).into_response(),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn get_book(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let db = state.db.lock().unwrap();
    let result = db.query_row(
        &format!("SELECT {COLS} FROM books WHERE id = ?1"),
        params![id],
        row_to_book,
    );
    match result {
        Ok(book) => Json(book).into_response(),
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            error_response(StatusCode::NOT_FOUND, "book not found")
        }
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn update_book(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<BookInput>,
) -> Response {
    let (title, author) = match validate(&input) {
        Ok(v) => v,
        Err(msg) => return error_response(StatusCode::BAD_REQUEST, &msg),
    };
    let isbn = input.isbn.and_then(|s| {
        let t = s.trim();
        if t.is_empty() { None } else { Some(t.to_string()) }
    });
    let db = state.db.lock().unwrap();
    let changed = db.execute(
        "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
        params![title, author, input.year, isbn, id],
    );
    match changed {
        Ok(0) => error_response(StatusCode::NOT_FOUND, "book not found"),
        Ok(_) => {
            let book = db.query_row(
                &format!("SELECT {COLS} FROM books WHERE id = ?1"),
                params![id],
                row_to_book,
            );
            match book {
                Ok(book) => Json(book).into_response(),
                Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            }
        }
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn delete_book(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let db = state.db.lock().unwrap();
    match db.execute("DELETE FROM books WHERE id = ?1", params![id]) {
        Ok(0) => error_response(StatusCode::NOT_FOUND, "book not found"),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub fn create_app(db_path: &str) -> Router {
    let conn = Connection::open(db_path).expect("failed to open SQLite database");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT
        );",
    )
    .expect("failed to initialize books table");

    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
    };

    Router::new()
        .route("/health", get(health))
        .route("/books", post(create_book).get(list_books))
        .route(
            "/books/{id}",
            get(get_book).put(update_book).delete(delete_book),
        )
        .with_state(state)
}
