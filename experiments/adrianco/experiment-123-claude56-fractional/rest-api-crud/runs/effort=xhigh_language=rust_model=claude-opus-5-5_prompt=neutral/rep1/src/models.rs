//! Domain types shared by the HTTP layer and the storage layer.

use serde::{Deserialize, Serialize};

/// A book as stored in the database and returned by the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    /// Publication year. `null` when unknown.
    pub year: Option<i32>,
    /// ISBN-10 or ISBN-13, stored as supplied (trimmed). `null` when unknown.
    pub isbn: Option<String>,
    /// RFC 3339 / ISO 8601 UTC timestamp of creation.
    pub created_at: String,
    /// RFC 3339 / ISO 8601 UTC timestamp of the last modification.
    pub updated_at: String,
}

/// Validated data needed to create a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Validated changes to apply to an existing book.
///
/// For each field, `None` means "leave unchanged". For the nullable fields
/// (`year`, `isbn`), `Some(None)` means "clear the value".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookPatch {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<Option<i32>>,
    pub isbn: Option<Option<String>>,
}

impl BookPatch {
    /// True when the patch would not change anything.
    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.author.is_none() && self.year.is_none() && self.isbn.is_none()
    }
}
