use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::model::{Book, NewBook};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT    NOT NULL,
    author TEXT    NOT NULL,
    year   INTEGER,
    isbn   TEXT
);";

/// SQLite-backed book storage. A single connection guarded by a mutex is
/// sufficient for this service's scale.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        Self::from_connection(Connection::open(path)?)
    }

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
        self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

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
            .query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                params![id],
                row_to_book,
            )
            .optional()
    }

    /// Lists books ordered by id. If `author` is given, matches case-insensitively.
    pub fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let conn = self.conn();
        let rows = match author {
            Some(a) => {
                let mut stmt = conn.prepare(
                    "SELECT id, title, author, year, isbn FROM books
                     WHERE author = ?1 COLLATE NOCASE ORDER BY id",
                )?;
                let rows = stmt
                    .query_map(params![a], row_to_book)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
            None => {
                let mut stmt = conn
                    .prepare("SELECT id, title, author, year, isbn FROM books ORDER BY id")?;
                let rows = stmt
                    .query_map([], row_to_book)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
        };
        Ok(rows)
    }

    /// Replaces the book's fields. Returns `None` if no book has that id.
    pub fn update(&self, id: i64, book: &NewBook) -> rusqlite::Result<Option<Book>> {
        let changed = self.conn().execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![book.title, book.author, book.year, book.isbn, id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        self.get(id)
    }

    /// Returns `true` if a book was deleted.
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
