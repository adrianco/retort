//! Data models and request/response types for the Book API.

use serde::{Deserialize, Serialize};

/// A book as stored in the database and returned by the API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Payload accepted by POST /books and PUT /books/{id}.
///
/// `title` and `author` are required (validated by the handlers); `year`
/// and `isbn` are optional.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Validate the input, returning the trimmed title/author or an error
    /// message suitable for a 400 response.
    pub fn validate(self) -> Result<ValidatedBookInput, String> {
        let title = self
            .title
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| "'title' is required and must be a non-empty string".to_string())?;
        let author = self
            .author
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .ok_or_else(|| "'author' is required and must be a non-empty string".to_string())?;

        Ok(ValidatedBookInput {
            title,
            author,
            year: self.year,
            isbn: self.isbn,
        })
    }
}

/// A book input that has passed validation.
#[derive(Debug, Clone)]
pub struct ValidatedBookInput {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Query parameters for GET /books (optional author filter).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListQuery {
    pub author: Option<String>,
}

/// Generic JSON message envelope used for simple responses (e.g. delete).
#[derive(Debug, Clone, Serialize)]
pub struct MessageResponse {
    pub message: String,
}

/// Error envelope returned for failed requests.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

impl ErrorResponse {
    pub fn new(error: impl Into<String>) -> Self {
        Self {
            error: error.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_missing_title() {
        let input = BookInput {
            title: None,
            author: Some("Author".into()),
            year: None,
            isbn: None,
        };
        assert!(input.validate().is_err());
    }

    #[test]
    fn validate_rejects_empty_author() {
        let input = BookInput {
            title: Some("Title".into()),
            author: Some("   ".into()),
            year: None,
            isbn: None,
        };
        assert!(input.validate().is_err());
    }

    #[test]
    fn validate_accepts_valid_input() {
        let input = BookInput {
            title: Some("The Hobbit".into()),
            author: Some("J.R.R. Tolkien".into()),
            year: Some(1937),
            isbn: Some("978-0261103283".into()),
        };
        let validated = input.validate().unwrap();
        assert_eq!(validated.title, "The Hobbit");
        assert_eq!(validated.author, "J.R.R. Tolkien");
        assert_eq!(validated.year, Some(1937));
    }
}