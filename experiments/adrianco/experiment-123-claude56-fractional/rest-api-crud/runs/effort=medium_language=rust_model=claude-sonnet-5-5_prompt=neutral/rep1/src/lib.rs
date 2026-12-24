use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub type Db = Arc<Mutex<Connection>>;
type ApiErr = (StatusCode, Json<Value>);

#[derive(Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

#[derive(Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub author: Option<String>,
}

pub fn open_db(path: &str) -> Db {
    let conn = Connection::open(path).expect("open db");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT
        );",
    )
    .expect("init schema");
    Arc::new(Mutex::new(conn))
}

pub fn app(db: Db) -> Router {
    Router::new()
        .route("/health", get(|| async { Json(json!({"status": "ok"})) }))
        .route("/books", get(list).post(create))
        .route("/books/:id", get(get_one).put(update).delete(remove))
        .with_state(db)
}

fn err(code: StatusCode, msg: &str) -> ApiErr {
    (code, Json(json!({ "error": msg })))
}

fn internal(e: rusqlite::Error) -> ApiErr {
    err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())
}

/// Returns validated (title, author) trimmed.
fn validate(i: &BookInput) -> Result<(String, String), ApiErr> {
    let clean = |s: &Option<String>| s.as_deref().map(str::trim).unwrap_or("").to_string();
    let (t, a) = (clean(&i.title), clean(&i.author));
    if t.is_empty() {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "title is required"));
    }
    if a.is_empty() {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "author is required"));
    }
    Ok((t, a))
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Book> {
    Ok(Book { id: r.get(0)?, title: r.get(1)?, author: r.get(2)?, year: r.get(3)?, isbn: r.get(4)? })
}

fn fetch(c: &Connection, id: i64) -> Result<Option<Book>, ApiErr> {
    c.query_row("SELECT id,title,author,year,isbn FROM books WHERE id=?1", [id], row)
        .optional()
        .map_err(internal)
}

async fn create(State(db): State<Db>, Json(i): Json<BookInput>) -> Result<(StatusCode, Json<Book>), ApiErr> {
    let (t, a) = validate(&i)?;
    let c = db.lock().unwrap();
    c.execute(
        "INSERT INTO books (title,author,year,isbn) VALUES (?1,?2,?3,?4)",
        params![t, a, i.year, i.isbn],
    )
    .map_err(internal)?;
    let id = c.last_insert_rowid();
    Ok((StatusCode::CREATED, Json(fetch(&c, id)?.unwrap())))
}

async fn list(State(db): State<Db>, Query(q): Query<ListQuery>) -> Result<Json<Vec<Book>>, ApiErr> {
    let c = db.lock().unwrap();
    let mut st = c
        .prepare("SELECT id,title,author,year,isbn FROM books WHERE (?1 IS NULL OR author=?1) ORDER BY id")
        .map_err(internal)?;
    let books = st
        .query_map([q.author], row)
        .map_err(internal)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(internal)?;
    Ok(Json(books))
}

async fn get_one(State(db): State<Db>, Path(id): Path<i64>) -> Result<Json<Book>, ApiErr> {
    let c = db.lock().unwrap();
    fetch(&c, id)?.map(Json).ok_or_else(|| err(StatusCode::NOT_FOUND, "book not found"))
}

async fn update(State(db): State<Db>, Path(id): Path<i64>, Json(i): Json<BookInput>) -> Result<Json<Book>, ApiErr> {
    let (t, a) = validate(&i)?;
    let c = db.lock().unwrap();
    let n = c
        .execute(
            "UPDATE books SET title=?1,author=?2,year=?3,isbn=?4 WHERE id=?5",
            params![t, a, i.year, i.isbn, id],
        )
        .map_err(internal)?;
    if n == 0 {
        return Err(err(StatusCode::NOT_FOUND, "book not found"));
    }
    Ok(Json(fetch(&c, id)?.unwrap()))
}

async fn remove(State(db): State<Db>, Path(id): Path<i64>) -> Result<StatusCode, ApiErr> {
    let n = db.lock().unwrap().execute("DELETE FROM books WHERE id=?1", [id]).map_err(internal)?;
    if n == 0 {
        Err(err(StatusCode::NOT_FOUND, "book not found"))
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}
