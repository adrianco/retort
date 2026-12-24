use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, Result, Row, params};

use crate::model::{Book, NewBook};

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT NOT NULL,
        author TEXT NOT NULL COLLATE NOCASE,
        year   INTEGER,
        isbn   TEXT
    );
    CREATE INDEX IF NOT EXISTS books_author ON books (author);
";

/// SQLite-backed book storage. Cloning yields another handle to the same database.
///
/// Methods block; call them off the async executor.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    /// Opens the database file, creating it and its schema if needed.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// Opens a private database that lives only as long as the store.
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        // Each operation is a single statement, so a panic elsewhere cannot
        // leave the connection half-updated and a poisoned lock is safe to reuse.
        f(&self.conn.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Checks that the database is answering queries.
    pub fn ping(&self) -> Result<()> {
        self.with_conn(|c| {
            c.query_row("SELECT 1 FROM (SELECT count(*) FROM books)", [], |_| Ok(()))
        })
    }

    pub fn create(&self, book: &NewBook) -> Result<Book> {
        self.with_conn(|c| {
            c.query_row(
                "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)
                 RETURNING id, title, author, year, isbn",
                params![book.title, book.author, book.year, book.isbn],
                from_row,
            )
        })
    }

    /// Lists books in creation order, optionally only those by `author`
    /// (whole name, ignoring ASCII case).
    pub fn list(&self, author: Option<&str>) -> Result<Vec<Book>> {
        const SELECT: &str = "SELECT id, title, author, year, isbn FROM books";
        self.with_conn(|c| match author {
            Some(author) => c
                .prepare_cached(&format!("{SELECT} WHERE author = ?1 ORDER BY id"))?
                .query_map([author], from_row)?
                .collect(),
            None => c
                .prepare_cached(&format!("{SELECT} ORDER BY id"))?
                .query_map([], from_row)?
                .collect(),
        })
    }

    pub fn get(&self, id: i64) -> Result<Option<Book>> {
        self.with_conn(|c| {
            c.query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                [id],
                from_row,
            )
            .optional()
        })
    }

    /// Replaces every field of a book. Returns `None` if it does not exist.
    pub fn update(&self, id: i64, book: &NewBook) -> Result<Option<Book>> {
        self.with_conn(|c| {
            c.query_row(
                "UPDATE books SET title = ?2, author = ?3, year = ?4, isbn = ?5 WHERE id = ?1
                 RETURNING id, title, author, year, isbn",
                params![id, book.title, book.author, book.year, book.isbn],
                from_row,
            )
            .optional()
        })
    }

    /// Deletes a book, returning whether it existed.
    pub fn delete(&self, id: i64) -> Result<bool> {
        self.with_conn(|c| Ok(c.execute("DELETE FROM books WHERE id = ?1", [id])? > 0))
    }
}

fn from_row(row: &Row) -> Result<Book> {
    Ok(Book {
        id: row.get("id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        year: row.get("year")?,
        isbn: row.get("isbn")?,
    })
}
