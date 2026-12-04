//! SQLite-backed storage for books.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::model::{Book, NewBook};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
);";

const SELECT_ALL: &str = "SELECT id, title, author, year, isbn FROM books";

/// Thread-safe handle to the SQLite database.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Opens (or creates) a database file and ensures the schema exists.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        Self::from_connection(Connection::open(path)?)
    }

    /// Creates a fresh in-memory database; useful for tests.
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cheap connectivity check used by the health endpoint.
    pub fn ping(&self) -> rusqlite::Result<()> {
        self.conn().query_row("SELECT 1", [], |_| Ok(()))
    }

    pub fn insert(&self, book: &NewBook) -> rusqlite::Result<Book> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![book.title, book.author, book.year, book.isbn],
        )?;
        Ok(Book {
            id: conn.last_insert_rowid(),
            title: book.title.clone(),
            author: book.author.clone(),
            year: book.year,
            isbn: book.isbn.clone(),
        })
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Book>> {
        self.conn()
            .query_row(&format!("{SELECT_ALL} WHERE id = ?1"), params![id], row_to_book)
            .optional()
    }

    /// Lists books ordered by id. If `author` is given, only exact
    /// (case-insensitive) matches are returned.
    pub fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let conn = self.conn();
        let books = match author {
            Some(author) => {
                let mut stmt =
                    conn.prepare(&format!("{SELECT_ALL} WHERE author = ?1 COLLATE NOCASE ORDER BY id"))?;
                let rows = stmt
                    .query_map(params![author], row_to_book)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
            None => {
                let mut stmt = conn.prepare(&format!("{SELECT_ALL} ORDER BY id"))?;
                let rows = stmt
                    .query_map([], row_to_book)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
        };
        Ok(books)
    }

    /// Replaces all fields of a book. Returns `None` if no book has `id`.
    pub fn update(&self, id: i64, book: &NewBook) -> rusqlite::Result<Option<Book>> {
        let changed = self.conn().execute(
            "UPDATE books SET title = ?2, author = ?3, year = ?4, isbn = ?5 WHERE id = ?1",
            params![id, book.title, book.author, book.year, book.isbn],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        Ok(Some(Book {
            id,
            title: book.title.clone(),
            author: book.author.clone(),
            year: book.year,
            isbn: book.isbn.clone(),
        }))
    }

    /// Deletes a book. Returns `false` if no book has `id`.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let changed = self
            .conn()
            .execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }
}

fn row_to_book(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}
