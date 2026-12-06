//! SQLite-backed storage for the book collection.

use crate::models::{Book, NewBook};
use rusqlite::{params, Connection, Row};
use tokio::sync::Mutex;

/// Repository wrapping a single SQLite connection.
///
/// The connection is guarded by an async mutex so handlers can share it
/// safely across tasks. All queries use bound parameters (no interpolation).
pub struct BookRepo {
    conn: Mutex<Connection>,
}

impl BookRepo {
    /// Open the database at `db_path` and create the `books` table if needed.
    pub fn new(db_path: &str) -> rusqlite::Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS books (
                id     INTEGER PRIMARY KEY AUTOINCREMENT,
                title  TEXT NOT NULL,
                author TEXT NOT NULL,
                year   INTEGER,
                isbn   TEXT
            );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Insert a new book and return it (with its generated id).
    pub async fn create(&self, book: &NewBook) -> rusqlite::Result<Book> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![book.title, book.author, book.year, book.isbn],
        )?;
        let id = conn.last_insert_rowid();
        Ok(Book {
            id,
            title: book.title.clone(),
            author: book.author.clone(),
            year: book.year,
            isbn: book.isbn.clone(),
        })
    }

    /// List all books, optionally filtered by a case-insensitive author
    /// substring match.
    pub async fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let conn = self.conn.lock().await;
        let books = match author {
            Some(filter) => {
                let mut stmt = conn.prepare(
                    "SELECT id, title, author, year, isbn FROM books
                     WHERE LOWER(author) LIKE '%' || LOWER(?1) || '%'
                     ORDER BY id",
                )?;
                let rows = stmt
                    .query_map(params![filter], row_to_book)?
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
        Ok(books)
    }

    /// Fetch a single book by id, or `None` if it does not exist.
    pub async fn get(&self, id: i64) -> rusqlite::Result<Option<Book>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn
            .prepare("SELECT id, title, author, year, isbn FROM books WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![id], row_to_book)?;
        match rows.next() {
            Some(book) => Ok(Some(book?)),
            None => Ok(None),
        }
    }

    /// Replace the mutable fields of an existing book.
    ///
    /// Returns the updated book, or `None` if no book with `id` exists.
    pub async fn update(&self, id: i64, book: &NewBook) -> rusqlite::Result<Option<Book>> {
        let conn = self.conn.lock().await;
        let changed = conn.execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![book.title, book.author, book.year, book.isbn, id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        let mut stmt = conn
            .prepare("SELECT id, title, author, year, isbn FROM books WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![id], row_to_book)?;
        match rows.next() {
            Some(b) => Ok(Some(b?)),
            None => Ok(None),
        }
    }

    /// Delete a book by id. Returns true if a row was removed.
    pub async fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().await;
        let changed = conn.execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }
}

fn row_to_book(row: &Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get("id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        year: row.get("year")?,
        isbn: row.get("isbn")?,
    })
}
