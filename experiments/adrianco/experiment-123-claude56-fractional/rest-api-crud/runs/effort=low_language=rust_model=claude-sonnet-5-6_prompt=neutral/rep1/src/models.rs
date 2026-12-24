//! Request and response types, and input validation.

use serde::{Deserialize, Serialize};

use crate::error::ApiError;

#[derive(Debug, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Body of POST and PUT requests, before validation.
#[derive(Debug, Deserialize)]
pub struct BookInput {
    title: Option<String>,
    author: Option<String>,
    year: Option<i32>,
    isbn: Option<String>,
}

/// A validated book that has no ID yet.
#[derive(Debug)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

impl BookInput {
    pub fn validate(self) -> Result<NewBook, ApiError> {
        let title = non_blank(self.title);
        let author = non_blank(self.author);
        match (title, author) {
            (Some(title), Some(author)) => Ok(NewBook {
                title,
                author,
                year: self.year,
                isbn: non_blank(self.isbn),
            }),
            (title, author) => {
                let mut missing = Vec::new();
                if title.is_none() {
                    missing.push("title is required");
                }
                if author.is_none() {
                    missing.push("author is required");
                }
                Err(ApiError::Validation(missing.join(", ")))
            }
        }
    }
}

/// Trims the value, treating an empty result as absent.
fn non_blank(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}
