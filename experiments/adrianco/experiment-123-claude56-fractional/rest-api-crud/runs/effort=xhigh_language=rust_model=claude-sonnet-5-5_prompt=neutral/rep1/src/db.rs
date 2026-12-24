//! SQLite persistence layer.
//!
//! A single `rusqlite::Connection` is shared behind a mutex (SQLite serialises
//! writers anyway). Every operation runs on tokio's blocking pool so slow disk
//! I/O never stalls the async executor.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::models::{Book, BookInput};

/// Opaque database failure (the message is for server logs only).
#[derive(Debug)]
pub struct DbError(String);

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError(e.to_string())
    }
}

pub type DbResult<T> = Result<T, DbError>;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS books (
        id     INTEGER PRIMARY KEY AUTOINCREMENT,
        title  TEXT    NOT NULL,
        author TEXT    NOT NULL,
        year   INTEGER,
        isbn   TEXT
    );
    CREATE INDEX IF NOT EXISTS idx_books_author ON books (author COLLATE NOCASE);
";

const SELECT_COLUMNS: &str = "id, title, author, year, isbn";

fn book_from_row(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
    })
}

/// Cheaply cloneable handle to the book database.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    /// Open (creating if necessary) a database file and ensure the schema exists.
    pub fn open(path: &str) -> DbResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;")?;
        Self::from_connection(conn)
    }

    /// A private in-memory database; contents vanish when the last handle drops.
    pub fn open_in_memory() -> DbResult<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> DbResult<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Db {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Run `f` against the connection on the blocking thread pool.
    async fn run<T, F>(&self, f: F) -> DbResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let guard: MutexGuard<'_, Connection> =
                conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            f(&guard).map_err(DbError::from)
        })
        .await
        .map_err(|e| DbError(format!("database task failed: {e}")))?
    }

    /// Verify the database answers queries (used by the health check).
    pub async fn ping(&self) -> DbResult<()> {
        self.run(|c| c.query_row("SELECT 1", [], |_| Ok(()))).await
    }

    pub async fn insert(&self, input: BookInput) -> DbResult<Book> {
        self.run(move |c| {
            c.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
                params![input.title, input.author, input.year, input.isbn],
            )?;
            Ok(Book {
                id: c.last_insert_rowid(),
                title: input.title,
                author: input.author,
                year: input.year,
                isbn: input.isbn,
            })
        })
        .await
    }

    pub async fn get(&self, id: i64) -> DbResult<Option<Book>> {
        self.run(move |c| {
            c.query_row(
                &format!("SELECT {SELECT_COLUMNS} FROM books WHERE id = ?1"),
                [id],
                book_from_row,
            )
            .optional()
        })
        .await
    }

    /// All books ordered by id, optionally restricted to one author
    /// (exact match, ASCII case-insensitive).
    pub async fn list(&self, author: Option<String>) -> DbResult<Vec<Book>> {
        self.run(move |c| {
            let rows = match author {
                Some(author) => {
                    let mut stmt = c.prepare(&format!(
                        "SELECT {SELECT_COLUMNS} FROM books \
                         WHERE author = ?1 COLLATE NOCASE ORDER BY id"
                    ))?;
                    stmt.query_map([author], book_from_row)?
                        .collect::<rusqlite::Result<Vec<_>>>()?
                }
                None => {
                    let mut stmt =
                        c.prepare(&format!("SELECT {SELECT_COLUMNS} FROM books ORDER BY id"))?;
                    stmt.query_map([], book_from_row)?
                        .collect::<rusqlite::Result<Vec<_>>>()?
                }
            };
            Ok(rows)
        })
        .await
    }

    /// Replace every field of book `id`; `None` if it does not exist.
    pub async fn update(&self, id: i64, input: BookInput) -> DbResult<Option<Book>> {
        self.run(move |c| {
            let changed = c.execute(
                "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
                params![input.title, input.author, input.year, input.isbn, id],
            )?;
            Ok((changed > 0).then_some(Book {
                id,
                title: input.title,
                author: input.author,
                year: input.year,
                isbn: input.isbn,
            }))
        })
        .await
    }

    /// Delete book `id`; returns whether a row was removed.
    pub async fn delete(&self, id: i64) -> DbResult<bool> {
        self.run(move |c| Ok(c.execute("DELETE FROM books WHERE id = ?1", [id])? > 0))
            .await
    }
}
