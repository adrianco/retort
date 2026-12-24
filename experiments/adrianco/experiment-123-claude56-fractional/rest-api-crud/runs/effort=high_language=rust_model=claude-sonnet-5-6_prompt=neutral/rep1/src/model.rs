//! Book types and input validation.

use serde::{Deserialize, Serialize};

/// A stored book.
#[derive(Debug, Clone, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// The request body for creating or replacing a book, before validation.
///
/// Every field is optional here so that a missing title or author produces a
/// readable validation message rather than a deserialization error.
#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// A validated book that has not necessarily been assigned an ID.
#[derive(Debug)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Trims text fields and checks that `title` and `author` are non-blank.
    /// A blank `isbn` is treated as absent.
    ///
    /// On failure, returns a message naming every offending field.
    pub fn validate(self) -> Result<NewBook, String> {
        let non_blank =
            |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

        match (non_blank(self.title), non_blank(self.author)) {
            (Some(title), Some(author)) => Ok(NewBook {
                title,
                author,
                year: self.year,
                isbn: non_blank(self.isbn),
            }),
            (None, Some(_)) => Err("title is required".into()),
            (Some(_), None) => Err("author is required".into()),
            (None, None) => Err("title is required; author is required".into()),
        }
    }
}
