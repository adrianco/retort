//! SQLite-backed storage for the book collection.

use rusqlite::{params, Connection};

use crate::models::{Book, ValidatedBookInput};

pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open (or create) the database at `path` and ensure the schema exists.
    ///
    /// Use `":memory:"` for an ephemeral in-memory database (used by tests).
    pub fn new(path: &str) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS books (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title TEXT NOT NULL,
                 author TEXT NOT NULL,
                 year INTEGER,
                 isbn TEXT
             );",
        )?;
        Ok(Self { conn })
    }

    /// Insert a new book and return it (including its generated id).
    pub fn create(&self, input: &ValidatedBookInput) -> rusqlite::Result<Book> {
        self.conn.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
            params![input.title, input.author, input.year, input.isbn],
        )?;

        let last_id = self.conn.last_insert_rowid();
        self.get(last_id)
            .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)
    }

    /// List all books, optionally filtered by an exact author match.
    pub fn list(&self, author_filter: Option<&str>) -> rusqlite::Result<Vec<Book>> {
        let (sql, params) = match author_filter {
            Some(author) => (
                "SELECT id, title, author, year, isbn FROM books WHERE author = ?1 ORDER BY id",
                vec![author.to_string()],
            ),
            None => (
                "SELECT id, title, author, year, isbn FROM books ORDER BY id".to_string(),
                vec![],
            ),
        };

        let mut stmt = self.conn.prepare(&sql)?;
        let books = stmt
            .query_map(rusqlite::params_from_iter(params), |row| {
                Ok(Book {
                    id: row.get("id")?,
                    title: row.get("title")?,
                    author: row.get("author")?,
                    year: row.get("year")?,
                    isbn: row.get("isbn")?,
                })
            })?
            .filter_map(Result::ok)
            .collect();

        Ok(books)
    }

    /// Fetch a single book by id, or `None` if it does not exist.
    pub fn get(&self, id: i64) -> Option<Book> {
        self.conn
            .query_row(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Book {
                        id: row.get("id")?,
                        title: row.get("title")?,
                        author: row.get("author")?,
                        year: row.get("year")?,
                        isbn: row.get("isbn")?,
                    })
                },
            )
            .ok()
    }

    /// Update an existing book. Returns the updated book, or `None` if the
    /// id does not exist.
    pub fn update(&self, id: i64, input: &ValidatedBookInput) -> rusqlite::Result<Option<Book>> {
        let rows_updated = self.conn.execute(
            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
            params![input.title, input.author, input.year, input.isbn, id],
        )?;

        if rows_updated == 0 {
            return Ok(None);
        }

        Ok(self.get(id))
    }

    /// Delete a book by id. Returns true if a row was deleted.
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        let rows_deleted = self.conn.execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(rows_deleted > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> Database {
        Database::new(":memory:").unwrap()
    }

    fn sample_input(title: &str, author: &str) -> ValidatedBookInput {
        ValidatedBookInput {
            title: title.to_string(),
            author: author.to_string(),
            year: Some(2020),
            isbn: Some("1234567890".to_string()),
        }
    }

    #[test]
    fn create_and_get_book() {
        let db = setup_db();
        let input = sample_input("Test Title", "Test Author");

        let created = db.create(&input).unwrap();
        assert_eq!(created.title, "Test Title");
        assert_eq!(created.author, "Test Author");
        assert_eq!(created.year, Some(2020));
        assert_eq!(created.isbn, Some("1234567890".to_string()));

        let fetched = db.get(created.id).unwrap();
        assert_eq!(fetched.id, created.id);
        assert_eq!(fetched.title, "Test Title");
    }

    #[test]
    fn list_books_with_filter() {
        let db = setup_db();

        db.create(&sample_input("Mathematics", "Geoffrey Tinyint")).unwrap();
        db.create(&sample_input("Code Complete", "Stefan Mcconnell")).unwrap();
        db.create(&sample_input("JavaScript", "David Flanagan")).unwrap();
        db.create(&sample_input("Code Complete", "Geoffrey Tinyint")).unwrap();

        let all = db.list(None).unwrap();
        assert_eq!(all.len(), 4);

        let filtered = db.list(Some("Geoffrey Tinyint")).unwrap();
        assert_eq!(filtered.len(), 2);
        assert!(filtered.iter().all(|b| b.author == "Geoffrey Tinyint"));

        let none = db.list(Some("Nonexistent")).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn update_book() {
        let db = setup_db();
        let mut input = sample_input("Original Title", "Original Author");
        let created = db.create(&input).unwrap();

        input.title = "Updated Title";
        input.author = "Updated Author";

        let update = db
            .update(created.id, &input)
            .unwrap()
            .unwrap();
        assert_eq!(update.title, "Updated Title");
        assert_eq!(update.author, "Updated Author");
    }

    #[test]
    fn delete_book() {
        let db = setup_db();
        let input = sample_input("Delete Me", "Some Author");

        let created = db.create(&input).unwrap();
        let deleted = db.delete(created.id).unwrap();
        assert!(deleted);

        let fetched = db.get(created.id).unwrap();
        assert!(fetched.is_none());
    }

    #[test]
    fn delete_nonexistent_returns_false() {
        let db = setup_db();
        let result = db.delete(9999).unwrap();
        assert!(!result);
    }

    #[test]
    fn update_nonexistent_returns_none() {
        let db = setup_db();
        let input = sample_input("Fake", "Author");
        let result = db.update(9999, &input).unwrap();
        assert!(result.is_none());
    }
}