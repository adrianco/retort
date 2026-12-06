//! SQLite-backed storage for the book collection.
//!
//! A single `rusqlite::Connection` is shared behind a `Mutex` wrapped in an
//! `Arc` (axum state). All operations are short synchronous transactions.

use crate::error::AppError;
use crate::models::{Book, ValidatedBookInput};
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::{Arc, Mutex, MutexGuard};

pub type Db = Arc<Mutex<Connection>>;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT    NOT NULL,
    author TEXT    NOT NULL,
    year   INTEGER,
    isbn   TEXT
);
";

/// Open (or create) the SQLite database at `path` and ensure the schema
/// exists. Use `":memory:"` for an ephemeral database (handy in tests).
pub fn init(path: &str) -> Result<Db, AppError> {
    let conn = Connection::open(path).map_err(|e| AppError::internal(e.to_string()))?;
    conn.execute_batch(SCHEMA)
        .map_err(|e| AppError::internal(e.to_string()))?;
    Ok(Arc::new(Mutex::new(conn)))
}

fn lock(db: &Db) -> MutexGuard<'_, Connection> {
    // Recover from a poisoned lock: a panic in one request must not wedge
    // the whole service, and every statement here is individually atomic.
    db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Escape LIKE wildcard characters so user-supplied filters are matched
/// literally (we still rely on SQLite's default case-insensitive LIKE for
/// ASCII text).
fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '%' | '_' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn row_to_book(row: &rusqlite::Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get("id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        year: row.get("year")?,
        isbn: row.get("isbn")?,
    })
}

const SELECT_BOOK: &str = "SELECT id, title, author, year, isbn FROM books";

/// Insert a new book and return it with its generated id.
pub fn create(db: &Db, input: &ValidatedBookInput) -> Result<Book, AppError> {
    let conn = lock(db);
    conn.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
        params![input.title, input.author, input.year, input.isbn],
    )
    .map_err(|e| AppError::internal(e.to_string()))?;
    let id = conn.last_insert_rowid();
    Ok(Book {
        id,
        title: input.title.clone(),
        author: input.author.clone(),
        year: input.year,
        isbn: input.isbn.clone(),
    })
}

/// List all books ordered by id. When `author_filter` is `Some`, keep only
/// books whose author contains the filter (case-insensitive substring match).
pub fn list(db: &Db, author_filter: Option<&str>) -> Result<Vec<Book>, AppError> {
    let conn = lock(db);
    let mut books = Vec::new();
    match author_filter {
        Some(filter) => {
            let pattern = format!("%{}%", escape_like(filter));
            let mut stmt = conn
                .prepare(&format!(
                    "{SELECT_BOOK} WHERE author LIKE ?1 ESCAPE '\\' ORDER BY id"
                ))
                .map_err(|e| AppError::internal(e.to_string()))?;
            let rows = stmt
                .query_map(params![pattern], row_to_book)
                .map_err(|e| AppError::internal(e.to_string()))?;
            for row in rows {
                books.push(row.map_err(|e| AppError::internal(e.to_string()))?);
            }
        }
        None => {
            let mut stmt = conn
                .prepare(&format!("{SELECT_BOOK} ORDER BY id"))
                .map_err(|e| AppError::internal(e.to_string()))?;
            let rows = stmt
                .query_map([], row_to_book)
                .map_err(|e| AppError::internal(e.to_string()))?;
            for row in rows {
                books.push(row.map_err(|e| AppError::internal(e.to_string()))?);
            }
        }
    }
    Ok(books)
}

/// Fetch one book by id, or `NotFound`.
pub fn get(db: &Db, id: i64) -> Result<Book, AppError> {
    let conn = lock(db);
    conn.query_row(
        &format!("{SELECT_BOOK} WHERE id = ?1"),
        params![id],
        row_to_book,
    )
    .optional()
    .map_err(|e| AppError::internal(e.to_string()))?
    .ok_or_else(|| AppError::not_found(format!("book with id {id} not found")))
}

/// Replace the book with the given id. Returns the updated book, or
/// `NotFound` if no such book exists.
pub fn update(db: &Db, id: i64, input: &ValidatedBookInput) -> Result<Book, AppError> {
    let conn = lock(db);
    let changed = conn
        .execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![input.title, input.author, input.year, input.isbn, id],
        )
        .map_err(|e| AppError::internal(e.to_string()))?;
    if changed == 0 {
        return Err(AppError::not_found(format!(
            "book with id {id} not found"
        )));
    }
    conn.query_row(
        &format!("{SELECT_BOOK} WHERE id = ?1"),
        params![id],
        row_to_book,
    )
    .map_err(|e| AppError::internal(e.to_string()))
}

/// Delete the book with the given id. Returns `NotFound` if it does not
/// exist.
pub fn delete(db: &Db, id: i64) -> Result<(), AppError> {
    let conn = lock(db);
    let changed = conn
        .execute("DELETE FROM books WHERE id = ?1", params![id])
        .map_err(|e| AppError::internal(e.to_string()))?;
    if changed == 0 {
        return Err(AppError::not_found(format!(
            "book with id {id} not found"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: &str, author: &str) -> ValidatedBookInput {
        ValidatedBookInput {
            title: title.to_string(),
            author: author.to_string(),
            year: Some(1984),
            isbn: Some("978-0441478125".to_string()),
        }
    }

    #[test]
    fn crud_round_trip() {
        let db = init(":memory:").unwrap();
        let book = create(&db, &input("Neuromancer", "William Gibson")).unwrap();
        assert!(book.id > 0);

        let fetched = get(&db, book.id).unwrap();
        assert_eq!(fetched, book);

        let mut updated_input = input("Neuromancer (Anniversary Edition)", "William Gibson");
        updated_input.year = Some(1988);
        let updated = update(&db, book.id, &updated_input).unwrap();
        assert_eq!(updated.title, "Neuromancer (Anniversary Edition)");
        assert_eq!(updated.year, Some(1988));

        delete(&db, book.id).unwrap();
        assert!(matches!(get(&db, book.id), Err(AppError::NotFound(_))));
    }

    #[test]
    fn author_filter_is_case_insensitive_substring() {
        let db = init(":memory:").unwrap();
        create(&db, &input("Dune", "Frank Herbert")).unwrap();
        create(&db, &input("Emma", "Jane Austen")).unwrap();

        let all = list(&db, None).unwrap();
        assert_eq!(all.len(), 2);

        let hers = list(&db, Some("herbert")).unwrap();
        assert_eq!(hers.len(), 1);
        assert_eq!(hers[0].author, "Frank Herbert");

        let none = list(&db, Some("tolkien")).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn update_and_delete_missing_book_are_not_found() {
        let db = init(":memory:").unwrap();
        assert!(matches!(update(&db, 999, &input("x", "y")), Err(AppError::NotFound(_))));
        assert!(matches!(delete(&db, 999), Err(AppError::NotFound(_))));
    }
}
