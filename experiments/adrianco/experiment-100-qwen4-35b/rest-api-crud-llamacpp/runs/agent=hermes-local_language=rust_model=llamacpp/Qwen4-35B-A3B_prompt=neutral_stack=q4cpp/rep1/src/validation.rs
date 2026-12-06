//! Input validation for book create/update payloads.

use crate::error::ApiError;
use crate::models::{BookInput, NewBook};

/// Validate a book payload and normalize it into a [`NewBook`].
///
/// `title` and `author` are required and must be non-empty after trimming.
/// `isbn`, when provided, is trimmed and treated as absent if blank.
pub fn validate_and_build(input: BookInput) -> Result<NewBook, ApiError> {
    let title = input.title.unwrap_or_default();
    let title = title.trim();
    if title.is_empty() {
        return Err(ApiError::BadRequest("title is required".to_string()));
    }

    let author = input.author.unwrap_or_default();
    let author = author.trim();
    if author.is_empty() {
        return Err(ApiError::BadRequest("author is required".to_string()));
    }

    Ok(NewBook {
        title: title.to_string(),
        author: author.to_string(),
        year: input.year,
        isbn: input
            .isbn
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    })
}
