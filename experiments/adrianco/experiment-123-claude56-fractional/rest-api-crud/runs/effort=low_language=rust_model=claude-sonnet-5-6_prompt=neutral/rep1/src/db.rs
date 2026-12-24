//! SQLite persistence.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::models::{Book, NewBook};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
)";

pub fn init(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)
}

fn from_row(row: &Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get("id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        year: row.get("year")?,
        isbn: row.get("isbn")?,
    })
}

pub fn insert(conn: &Connection, book: NewBook) -> rusqlite::Result<Book> {
    conn.query_row(
        "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4) RETURNING *",
        params![book.title, book.author, book.year, book.isbn],
        from_row,
    )
}

/// Lists books by ascending ID. The author filter is an exact match that
/// ignores ASCII case.
pub fn list(conn: &Connection, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
    let mut stmt = conn.prepare(
        "SELECT * FROM books WHERE ?1 IS NULL OR author = ?1 COLLATE NOCASE ORDER BY id",
    )?;
    let books = stmt.query_map([author], from_row)?.collect();
    books
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Book>> {
    conn.query_row("SELECT * FROM books WHERE id = ?1", [id], from_row)
        .optional()
}

pub fn update(conn: &Connection, id: i64, book: NewBook) -> rusqlite::Result<Option<Book>> {
    conn.query_row(
        "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5 RETURNING *",
        params![book.title, book.author, book.year, book.isbn, id],
        from_row,
    )
    .optional()
}

/// Returns whether a book was deleted.
pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM books WHERE id = ?1", [id])? > 0)
}
