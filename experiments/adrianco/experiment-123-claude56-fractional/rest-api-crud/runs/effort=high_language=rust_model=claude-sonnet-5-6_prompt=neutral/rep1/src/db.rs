//! SQLite persistence for books.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::model::{Book, NewBook};

/// A cloneable handle to the book database.
///
/// Queries run on Tokio's blocking thread pool so they don't stall the async
/// workers.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    /// Opens (creating if necessary) a database file.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// Opens a private in-memory database.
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
            )",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    async fn run<T, F>(&self, f: F) -> Result<T, DbError>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap_or_else(PoisonError::into_inner);
            f(&conn)
        })
        .await
        .map_err(|e| DbError(e.to_string()))?
        .map_err(|e| DbError(e.to_string()))
    }

    pub async fn ping(&self) -> Result<(), DbError> {
        self.run(|c| c.query_row("SELECT COUNT(*) FROM books", [], |_| Ok(())))
            .await
    }

    pub async fn create(&self, book: NewBook) -> Result<Book, DbError> {
        self.run(move |c| {
            c.query_row(
                "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)
                 RETURNING id, title, author, year, isbn",
                params![book.title, book.author, book.year, book.isbn],
                book_from_row,
            )
        })
        .await
    }

    /// Lists books in ID order. If `author` is given, only books whose author
    /// equals it (ignoring ASCII case) are returned.
    pub async fn list(&self, author: Option<String>) -> Result<Vec<Book>, DbError> {
        self.run(move |c| {
            let mut stmt = c.prepare(
                "SELECT id, title, author, year, isbn FROM books
                 WHERE ?1 IS NULL OR author = ?1 COLLATE NOCASE
                 ORDER BY id",
            )?;
            stmt.query_map(params![author], book_from_row)?.collect()
        })
        .await
    }

    pub async fn get(&self, id: i64) -> Result<Option<Book>, DbError> {
        self.run(move |c| {
            c.query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                params![id],
                book_from_row,
            )
            .optional()
        })
        .await
    }

    /// Replaces every field of a book. Returns `None` if the ID doesn't exist.
    pub async fn update(&self, id: i64, book: NewBook) -> Result<Option<Book>, DbError> {
        self.run(move |c| {
            c.query_row(
                "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4
                 WHERE id = ?5
                 RETURNING id, title, author, year, isbn",
                params![book.title, book.author, book.year, book.isbn, id],
                book_from_row,
            )
            .optional()
        })
        .await
    }

    /// Returns `false` if the ID doesn't exist.
    pub async fn delete(&self, id: i64) -> Result<bool, DbError> {
        self.run(move |c| Ok(c.execute("DELETE FROM books WHERE id = ?1", params![id])? > 0))
            .await
    }
}

fn book_from_row(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}

/// Any failure while talking to the database.
#[derive(Debug)]
pub struct DbError(pub String);
