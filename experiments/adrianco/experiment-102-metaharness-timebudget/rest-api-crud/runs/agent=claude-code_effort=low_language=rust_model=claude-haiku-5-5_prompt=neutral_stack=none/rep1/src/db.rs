use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::book::{Book, ValidBook};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT UNIQUE
);
";

/// SQLite-backed persistence for books.
pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        Self::from_connection(Connection::open(path)?)
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn insert(&self, book: &ValidBook) -> rusqlite::Result<Book> {
        self.conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![book.title, book.author, book.year, book.isbn],
        )?;
        Ok(Book {
            id: self.conn.last_insert_rowid(),
            title: book.title.clone(),
            author: book.author.clone(),
            year: book.year,
            isbn: book.isbn.clone(),
        })
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Book>> {
        self.conn
            .query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                params![id],
                row_to_book,
            )
            .optional()
    }

    /// Lists books ordered by id. If `author` is given, matches it case-insensitively.
    pub fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, author, year, isbn FROM books
             WHERE ?1 IS NULL OR author = ?1 COLLATE NOCASE
             ORDER BY id",
        )?;
        let rows = stmt.query_map(params![author], row_to_book)?;
        rows.collect()
    }

    /// Replaces all fields of an existing book. Returns `None` if the id does not exist.
    pub fn update(&self, id: i64, book: &ValidBook) -> rusqlite::Result<Option<Book>> {
        let changed = self.conn.execute(
            "UPDATE books SET title = ?2, author = ?3, year = ?4, isbn = ?5 WHERE id = ?1",
            params![id, book.title, book.author, book.year, book.isbn],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        self.get(id)
    }

    /// Returns `true` if a book was deleted.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let changed = self
            .conn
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
