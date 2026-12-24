use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const YEAR_RANGE: std::ops::RangeInclusive<i64> = -9999..=9999;

/// A stored book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// Unvalidated request body for creating or replacing a book.
///
/// Every field is optional here so that a missing `title` or `author` is
/// reported as a validation error rather than a deserialization failure.
#[derive(Debug, Default, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// Validated book data, ready to be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// Validation messages keyed by field name.
pub type FieldErrors = BTreeMap<&'static str, String>;

impl BookInput {
    /// Trims the text fields and checks every rule, reporting all failures at once.
    pub fn validate(self) -> Result<NewBook, FieldErrors> {
        let title = non_blank(self.title);
        let author = non_blank(self.author);

        let mut errors = FieldErrors::new();
        if title.is_none() {
            errors.insert("title", "title is required".into());
        }
        if author.is_none() {
            errors.insert("author", "author is required".into());
        }
        if self.year.is_some_and(|y| !YEAR_RANGE.contains(&y)) {
            errors.insert(
                "year",
                format!(
                    "year must be between {} and {}",
                    YEAR_RANGE.start(),
                    YEAR_RANGE.end()
                ),
            );
        }

        match (title, author) {
            (Some(title), Some(author)) if errors.is_empty() => Ok(NewBook {
                title,
                author,
                year: self.year,
                isbn: non_blank(self.isbn),
            }),
            _ => Err(errors),
        }
    }
}

fn non_blank(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: &str, author: &str) -> BookInput {
        BookInput {
            title: Some(title.into()),
            author: Some(author.into()),
            ..Default::default()
        }
    }

    #[test]
    fn trims_text_and_treats_blank_isbn_as_absent() {
        let book = BookInput {
            isbn: Some("  ".into()),
            ..input("  Dune ", " Frank Herbert")
        }
        .validate()
        .unwrap();
        assert_eq!(book.title, "Dune");
        assert_eq!(book.author, "Frank Herbert");
        assert_eq!(book.isbn, None);
    }

    #[test]
    fn reports_every_invalid_field() {
        let errors = BookInput {
            author: Some("   ".into()),
            year: Some(10_000),
            ..Default::default()
        }
        .validate()
        .unwrap_err();
        assert_eq!(
            errors.keys().copied().collect::<Vec<_>>(),
            ["author", "title", "year"]
        );
    }

    #[test]
    fn accepts_years_at_the_limits() {
        for year in [-9999, 0, 9999] {
            let book = BookInput {
                year: Some(year),
                ..input("T", "A")
            };
            assert!(book.validate().is_ok(), "year {year}");
        }
    }
}
