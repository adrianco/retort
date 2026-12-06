//! Data models and input validation for books.

use crate::error::AppError;
use serde::{Deserialize, Serialize};

/// A book as stored and returned by the API.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Raw payload accepted by POST /books and PUT /books/{id}.
///
/// All fields are optional at the serde level so that validation can emit
/// clear, field-specific error messages instead of generic serde failures.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// A [`BookInput`] that passed validation.
#[derive(Debug, Clone)]
pub struct ValidatedBookInput {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Enforce the API contract: `title` and `author` are required and must
    /// not be blank (whitespace-only counts as missing). Surrounding
    /// whitespace is trimmed from stored values.
    pub fn validate(self) -> Result<ValidatedBookInput, AppError> {
        let title = self.title.unwrap_or_default();
        let title = title.trim();
        if title.is_empty() {
            return Err(AppError::bad_request("'title' is required"));
        }

        let author = self.author.unwrap_or_default();
        let author = author.trim();
        if author.is_empty() {
            return Err(AppError::bad_request("'author' is required"));
        }

        Ok(ValidatedBookInput {
            title: title.to_string(),
            author: author.to_string(),
            year: self.year,
            isbn: self.isbn,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: Option<&str>, author: Option<&str>) -> BookInput {
        BookInput {
            title: title.map(str::to_string),
            author: author.map(str::to_string),
            year: None,
            isbn: None,
        }
    }

    #[test]
    fn valid_input_is_trimmed_and_accepted() {
        let v = input(Some("  Dune  "), Some(" Frank Herbert "))
            .validate()
            .unwrap();
        assert_eq!(v.title, "Dune");
        assert_eq!(v.author, "Frank Herbert");
    }

    #[test]
    fn missing_title_is_rejected() {
        let err = input(None, Some("Someone")).validate().unwrap_err();
        assert!(matches!(err, AppError::BadRequest(_)));
    }

    #[test]
    fn blank_title_is_rejected() {
        let err = input(Some("   "), Some("Someone")).validate().unwrap_err();
        assert!(matches!(err, AppError::BadRequest(_)));
    }

    #[test]
    fn missing_author_is_rejected() {
        let err = input(Some("Some Title"), None).validate().unwrap_err();
        assert!(matches!(err, AppError::BadRequest(_)));
    }

    #[test]
    fn blank_author_is_rejected() {
        let err = input(Some("Some Title"), Some("\t")).validate().unwrap_err();
        assert!(matches!(err, AppError::BadRequest(_)));
    }
}
