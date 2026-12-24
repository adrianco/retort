use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{params, Connection, OptionalExtension, Result, Row};

use crate::model::{Book, NewBook};

/// Cheaply cloneable handle to a single SQLite connection.
#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS books (
                id     INTEGER PRIMARY KEY AUTOINCREMENT,
                title  TEXT NOT NULL,
                author TEXT NOT NULL,
                year   INTEGER,
                isbn   TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_books_author ON books (author COLLATE NOCASE);",
        )?;
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        // Every operation is a single statement, so a panic elsewhere cannot
        // leave the connection half-updated and a poisoned lock is safe to use.
        f(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn ping(&self) -> Result<()> {
        self.with(|c| c.query_row("SELECT 1 FROM (SELECT count(*) FROM books)", [], |_| Ok(())))
    }

    pub fn create(&self, b: &NewBook) -> Result<Book> {
        self.with(|c| {
            c.query_row(
                "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)
                 RETURNING id, title, author, year, isbn",
                params![b.title, b.author, b.year, b.isbn],
                to_book,
            )
        })
    }

    /// List books in id order, optionally only those whose author matches
    /// exactly (ignoring ASCII case).
    pub fn list(&self, author: Option<&str>) -> Result<Vec<Book>> {
        const COLUMNS: &str = "SELECT id, title, author, year, isbn FROM books";
        self.with(|c| match author {
            Some(author) => c
                .prepare(&format!(
                    "{COLUMNS} WHERE author = ?1 COLLATE NOCASE ORDER BY id"
                ))?
                .query_map([author], to_book)?
                .collect(),
            None => c
                .prepare(&format!("{COLUMNS} ORDER BY id"))?
                .query_map([], to_book)?
                .collect(),
        })
    }

    pub fn get(&self, id: i64) -> Result<Option<Book>> {
        self.with(|c| {
            c.query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                [id],
                to_book,
            )
            .optional()
        })
    }

    /// Replace all fields of a book; `None` if it does not exist.
    pub fn update(&self, id: i64, b: &NewBook) -> Result<Option<Book>> {
        self.with(|c| {
            c.query_row(
                "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5
                 RETURNING id, title, author, year, isbn",
                params![b.title, b.author, b.year, b.isbn, id],
                to_book,
            )
            .optional()
        })
    }

    /// Returns whether a book was deleted.
    pub fn delete(&self, id: i64) -> Result<bool> {
        self.with(|c| Ok(c.execute("DELETE FROM books WHERE id = ?1", [id])? > 0))
    }
}

fn to_book(row: &Row) -> Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}
