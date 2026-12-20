use axum::{
    extract::{
        rejection::{JsonRejection, QueryRejection},
        Path, Query, State,
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Db(Arc<Mutex<Connection>>);

struct Error(StatusCode, String);
type Result<T> = std::result::Result<T, Error>;

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

fn internal(error: impl std::fmt::Display) -> Error {
    eprintln!("Database error: {error}");
    Error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database unavailable".into(),
    )
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        internal(error)
    }
}

impl Db {
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || {
            let connection = db.0.lock().map_err(internal)?;
            work(&connection)
        })
        .await
        .map_err(internal)?
    }
}

#[derive(Deserialize, Serialize)]
struct Fields {
    title: String,
    author: String,
    year: Option<i32>,
    isbn: Option<String>,
}

type BodyInput = std::result::Result<Json<Fields>, JsonRejection>;

fn validate(input: BodyInput) -> Result<Fields> {
    let Json(mut fields) = input.map_err(|e| Error(e.status(), e.body_text()))?;
    fields.title = fields.title.trim().into();
    fields.author = fields.author.trim().into();
    if fields.title.is_empty() || fields.author.is_empty() {
        return Err(Error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Title and author are required".into(),
        ));
    }
    Ok(fields)
}

#[derive(Serialize)]
struct Book {
    id: i64,
    #[serde(flatten)]
    fields: Fields,
}

fn read_book(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        fields: Fields {
            title: row.get(1)?,
            author: row.get(2)?,
            year: row.get(3)?,
            isbn: row.get(4)?,
        },
    })
}

fn parse_id(value: String) -> Result<i64> {
    value
        .parse()
        .map_err(|_| Error(StatusCode::BAD_REQUEST, "Invalid book ID".into()))
}

fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "Book not found".into())
}

async fn create(State(db): State<Db>, input: BodyInput) -> Result<impl IntoResponse> {
    let fields = validate(input)?;
    db.run(move |conn| {
        let id = conn.query_row(
            "INSERT INTO books(title,author,year,isbn) VALUES (?1,?2,?3,?4) RETURNING id",
            (&fields.title, &fields.author, fields.year, &fields.isbn),
            |row| row.get(0),
        )?;
        Ok((StatusCode::CREATED, Json(Book { id, fields })))
    })
    .await
}

#[derive(Deserialize)]
struct Filter {
    author: Option<String>,
}

async fn list(
    State(db): State<Db>,
    query: std::result::Result<Query<Filter>, QueryRejection>,
) -> Result<Json<Vec<Book>>> {
    let Query(filter) = query.map_err(|e| Error(e.status(), e.body_text()))?;
    db.run(move |conn| {
        let mut statement = conn.prepare("SELECT id,title,author,year,isbn FROM books WHERE ?1 IS NULL OR author = ?1 ORDER BY id")?;
        let rows = statement.query_map([filter.author],read_book)?;
        Ok(Json(rows.collect::<rusqlite::Result<Vec<_>>>()?))
    }).await
}

async fn fetch(State(db): State<Db>, Path(value): Path<String>) -> Result<Json<Book>> {
    let id = parse_id(value)?;
    db.run(move |conn| {
        let book = conn
            .query_row(
                "SELECT id,title,author,year,isbn FROM books WHERE id=?1",
                [id],
                read_book,
            )
            .optional()?
            .ok_or_else(missing)?;
        Ok(Json(book))
    })
    .await
}

async fn update(
    State(db): State<Db>,
    Path(value): Path<String>,
    input: BodyInput,
) -> Result<Json<Book>> {
    let id = parse_id(value)?;
    let fields = validate(input)?;
    db.run(move |conn| {
        if conn.execute(
            "UPDATE books SET title=?1,author=?2,year=?3,isbn=?4 WHERE id=?5",
            (&fields.title, &fields.author, fields.year, &fields.isbn, id),
        )? == 0
        {
            return Err(missing());
        }
        Ok(Json(Book { id, fields }))
    })
    .await
}

async fn delete(State(db): State<Db>, Path(value): Path<String>) -> Result<impl IntoResponse> {
    let id = parse_id(value)?;
    db.run(move |conn| {
        if conn.execute("DELETE FROM books WHERE id=?1", [id])? == 0 {
            return Err(missing());
        }
        Ok(Json(json!({"deleted":id})))
    })
    .await
}

fn app(conn: Connection) -> rusqlite::Result<Router> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT
    )",
    )?;
    Ok(Router::new()
        .route("/health", get(async || Json(json!({"status":"ok"}))))
        .route("/books", get(list).post(create))
        .route("/books/{id}", get(fetch).put(update).delete(delete))
        .fallback(async || Error(StatusCode::NOT_FOUND, "Route not found".into()))
        .method_not_allowed_fallback(async || {
            Error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed".into())
        })
        .with_state(Db(Arc::new(Mutex::new(conn)))))
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let router = app(Connection::open("books.sqlite3")?)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("Listening on http://{}", listener.local_addr()?);
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
