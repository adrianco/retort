//! SQLite persistence for books.
//!
//! A single [`rusqlite::Connection`] is shared behind a mutex. The methods here
//! are synchronous; the HTTP handlers call them from `spawn_blocking` so the
//! async runtime is never blocked on disk I/O.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::models::{Book, BookPatch, NewBook};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT    NOT NULL,
    author     TEXT    NOT NULL,
    year       INTEGER,
    isbn       TEXT,
    created_at TEXT    NOT NULL,
    updated_at TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);
";

/// Columns selected for every query that returns a [`Book`], in the order
/// expected by [`row_to_book`].
const BOOK_COLUMNS: &str = "id, title, author, year, isbn, created_at, updated_at";

/// SQL expression producing the current UTC time with millisecond precision,
/// e.g. `2026-12-23T21:33:00.123Z`.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Handle to the book database. Cheap to clone; all clones share one connection.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    /// Open (creating if necessary) a database file and apply the schema.
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        Self::init(conn)
    }

    /// Open a private, in-memory database. Useful for tests.
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock cannot leave the connection in a state
        // that is unsafe to reuse (SQLite rolls back incomplete statements), so
        // recover from poisoning instead of failing every later request.
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Verify the database is reachable and answering queries.
    pub fn ping(&self) -> rusqlite::Result<()> {
        self.conn()
            .query_row("SELECT 1", [], |row| row.get::<_, i64>(0))
            .map(|_| ())
    }

    /// Insert a new book and return it with its generated id and timestamps.
    pub fn create(&self, book: &NewBook) -> rusqlite::Result<Book> {
        let sql = format!(
            "INSERT INTO books (title, author, year, isbn, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, {NOW}, {NOW})
             RETURNING {BOOK_COLUMNS}"
        );
        self.conn().query_row(
            &sql,
            params![book.title, book.author, book.year, book.isbn],
            row_to_book,
        )
    }

    /// List books ordered by id. When `author` is given, only books whose
    /// author contains it (case-insensitively, for ASCII) are returned.
    pub fn list(&self, author: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let conn = self.conn();
        match author {
            Some(author) => {
                let sql = format!(
                    "SELECT {BOOK_COLUMNS} FROM books
                     WHERE author LIKE '%' || ?1 || '%' ESCAPE '\\'
                     ORDER BY id"
                );
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt.query_map([escape_like(author)], row_to_book)?;
                rows.collect()
            }
            None => {
                let sql = format!("SELECT {BOOK_COLUMNS} FROM books ORDER BY id");
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt.query_map([], row_to_book)?;
                rows.collect()
            }
        }
    }

    /// Fetch a single book, or `None` if no book has this id.
    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Book>> {
        let sql = format!("SELECT {BOOK_COLUMNS} FROM books WHERE id = ?1");
        self.conn().query_row(&sql, [id], row_to_book).optional()
    }

    /// Apply `patch` to the book with this id in a single atomic statement.
    /// Returns the updated book, or `None` if no book has this id.
    pub fn update(&self, id: i64, patch: &BookPatch) -> rusqlite::Result<Option<Book>> {
        let sql = format!(
            "UPDATE books SET
                 title      = COALESCE(?2, title),
                 author     = COALESCE(?3, author),
                 year       = CASE WHEN ?4 THEN ?5 ELSE year END,
                 isbn       = CASE WHEN ?6 THEN ?7 ELSE isbn END,
                 updated_at = {NOW}
             WHERE id = ?1
             RETURNING {BOOK_COLUMNS}"
        );
        self.conn()
            .query_row(
                &sql,
                params![
                    id,
                    patch.title,
                    patch.author,
                    patch.year.is_some(),
                    patch.year.flatten(),
                    patch.isbn.is_some(),
                    patch.isbn.clone().flatten(),
                ],
                row_to_book,
            )
            .optional()
    }

    /// Delete the book with this id. Returns `false` if it did not exist.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let affected = self
            .conn()
            .execute("DELETE FROM books WHERE id = ?1", [id])?;
        Ok(affected > 0)
    }
}

fn row_to_book(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        author: row.get(2)?,
        year: row.get(3)?,
        isbn: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

/// Escape `LIKE` wildcards so user input is matched literally (used with
/// `ESCAPE '\'`).
fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_book(title: &str, author: &str) -> NewBook {
        NewBook {
            title: title.into(),
            author: author.into(),
            year: Some(1965),
            isbn: None,
        }
    }

    #[test]
    fn create_then_get_round_trips() {
        let db = Db::open_in_memory().unwrap();
        let created = db.create(&new_book("Dune", "Frank Herbert")).unwrap();
        assert_eq!(created.id, 1);
        assert_eq!(created.title, "Dune");
        assert_eq!(created.year, Some(1965));
        assert!(created.created_at.ends_with('Z'));
        assert_eq!(db.get(created.id).unwrap(), Some(created));
        assert_eq!(db.get(999).unwrap(), None);
    }

    #[test]
    fn list_filters_by_author_substring_case_insensitively() {
        let db = Db::open_in_memory().unwrap();
        db.create(&new_book("Dune", "Frank Herbert")).unwrap();
        db.create(&new_book("Emma", "Jane Austen")).unwrap();
        db.create(&new_book("Persuasion", "Jane Austen")).unwrap();

        assert_eq!(db.list(None).unwrap().len(), 3);
        let austen: Vec<_> = db
            .list(Some("austen"))
            .unwrap()
            .into_iter()
            .map(|b| b.title)
            .collect();
        assert_eq!(austen, ["Emma", "Persuasion"]);
        assert!(db.list(Some("Tolkien")).unwrap().is_empty());
    }

    #[test]
    fn like_wildcards_in_filter_are_literal() {
        let db = Db::open_in_memory().unwrap();
        db.create(&new_book("A", "Someone")).unwrap();
        db.create(&new_book("B", "100% Author")).unwrap();
        db.create(&new_book("C", "under_score")).unwrap();

        let titles = |filter| -> Vec<String> {
            db.list(Some(filter))
                .unwrap()
                .into_iter()
                .map(|b| b.title)
                .collect()
        };
        assert_eq!(titles("%"), ["B"]);
        assert_eq!(titles("_"), ["C"]);
        assert_eq!(escape_like(r"a%b_c\d"), r"a\%b\_c\\d");
    }

    #[test]
    fn update_applies_only_provided_fields_and_can_clear_nullable_ones() {
        let db = Db::open_in_memory().unwrap();
        let mut original = new_book("Dune", "Frank Herbert");
        original.isbn = Some("9780441013593".into());
        let book = db.create(&original).unwrap();

        let patch = BookPatch {
            title: Some("Dune Messiah".into()),
            ..Default::default()
        };
        let updated = db.update(book.id, &patch).unwrap().unwrap();
        assert_eq!(updated.title, "Dune Messiah");
        assert_eq!(updated.author, "Frank Herbert");
        assert_eq!(updated.year, Some(1965));
        assert_eq!(updated.isbn.as_deref(), Some("9780441013593"));

        let clear = BookPatch {
            year: Some(None),
            isbn: Some(None),
            ..Default::default()
        };
        let cleared = db.update(book.id, &clear).unwrap().unwrap();
        assert_eq!(cleared.year, None);
        assert_eq!(cleared.isbn, None);
        assert_eq!(cleared.title, "Dune Messiah");

        assert_eq!(db.update(999, &patch).unwrap(), None);
    }

    #[test]
    fn delete_removes_book_and_ids_are_not_reused() {
        let db = Db::open_in_memory().unwrap();
        let first = db.create(&new_book("Dune", "Frank Herbert")).unwrap();
        assert!(db.delete(first.id).unwrap());
        assert!(!db.delete(first.id).unwrap());
        assert_eq!(db.get(first.id).unwrap(), None);

        let second = db.create(&new_book("Emma", "Jane Austen")).unwrap();
        assert!(
            second.id > first.id,
            "AUTOINCREMENT must not reuse deleted ids"
        );
    }

    #[test]
    fn ping_succeeds_on_open_database() {
        Db::open_in_memory().unwrap().ping().unwrap();
    }
}
