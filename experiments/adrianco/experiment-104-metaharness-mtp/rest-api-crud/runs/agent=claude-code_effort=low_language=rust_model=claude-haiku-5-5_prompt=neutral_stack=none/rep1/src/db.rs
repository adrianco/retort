//! SQLite persistence for books.

use std::path::Path;

use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};

use crate::book::{Book, NewBook};

/// Errors returned by the storage layer.
#[derive(Debug)]
pub enum DbError {
    NotFound,
    /// A uniqueness constraint was violated (e.g. duplicate ISBN).
    Conflict,
    Sqlite(rusqlite::Error),
}

impl From<rusqlite::Error> for DbError {
    fn from(err: rusqlite::Error) -> Self {
        match &err {
            rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::ConstraintViolation => {
                DbError::Conflict
            }
            _ => DbError::Sqlite(err),
        }
    }
}

/// Thin wrapper around a SQLite connection holding the books table.
pub struct Store {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT UNIQUE
);";

const COLUMNS: &str = "id, title, author, year, isbn";

impl Store {
    /// Opens (or creates) a database file and ensures the schema exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        Self::init(Connection::open(path)?)
    }

    /// Creates a fresh in-memory database; useful for tests.
    pub fn in_memory() -> Result<Self, DbError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, DbError> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn create(&self, book: &NewBook) -> Result<Book, DbError> {
        self.conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![book.title, book.author, book.year, book.isbn],
        )?;
        self.get(self.conn.last_insert_rowid())?.ok_or(DbError::NotFound)
    }

    pub fn get(&self, id: i64) -> Result<Option<Book>, DbError> {
        let book = self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM books WHERE id = ?1"),
                params![id],
                row_to_book,
            )
            .optional()?;
        Ok(book)
    }

    /// Lists books ordered by id. If `author` is given, only exact
    /// (case-insensitive) author matches are returned.
    pub fn list(&self, author: Option<&str>) -> Result<Vec<Book>, DbError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM books WHERE ?1 IS NULL OR author = ?1 COLLATE NOCASE ORDER BY id"
        ))?;
        let rows = stmt.query_map(params![author], row_to_book)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn update(&self, id: i64, book: &NewBook) -> Result<Book, DbError> {
        let changed = self.conn.execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![book.title, book.author, book.year, book.isbn, id],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        self.get(id)?.ok_or(DbError::NotFound)
    }

    pub fn delete(&self, id: i64) -> Result<(), DbError> {
        match self.conn.execute("DELETE FROM books WHERE id = ?1", params![id])? {
            0 => Err(DbError::NotFound),
            _ => Ok(()),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn new_book(title: &str, author: &str, isbn: Option<&str>) -> NewBook {
        NewBook {
            title: title.into(),
            author: author.into(),
            year: Some(1965),
            isbn: isbn.map(String::from),
        }
    }

    #[test]
    fn crud_round_trip() {
        let store = Store::in_memory().unwrap();
        let created = store.create(&new_book("Dune", "Frank Herbert", None)).unwrap();
        assert_eq!(store.get(created.id).unwrap(), Some(created.clone()));

        let updated = store
            .update(created.id, &new_book("Dune Messiah", "Frank Herbert", None))
            .unwrap();
        assert_eq!(updated.title, "Dune Messiah");

        store.delete(created.id).unwrap();
        assert!(store.get(created.id).unwrap().is_none());
        assert!(matches!(store.delete(created.id), Err(DbError::NotFound)));
    }

    #[test]
    fn duplicate_isbn_is_a_conflict() {
        let store = Store::in_memory().unwrap();
        store.create(&new_book("A", "X", Some("0306406152"))).unwrap();
        assert!(matches!(
            store.create(&new_book("B", "Y", Some("0306406152"))),
            Err(DbError::Conflict)
        ));
    }

    #[test]
    fn list_filters_by_author_case_insensitively() {
        let store = Store::in_memory().unwrap();
        store.create(&new_book("A", "Ursula K. Le Guin", None)).unwrap();
        store.create(&new_book("B", "Frank Herbert", None)).unwrap();
        assert_eq!(store.list(None).unwrap().len(), 2);
        let found = store.list(Some("ursula k. le guin")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "A");
    }
}
