//! Book domain types and input validation.

use serde::{Deserialize, Serialize};

/// A book as stored and returned by the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Raw request body. Fields are optional so that missing values produce
/// validation errors rather than opaque deserialization failures.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// A book that has passed validation and is ready to be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    /// Normalised ISBN: hyphens and spaces removed, upper-case `X` check digit.
    pub isbn: Option<String>,
}

impl BookInput {
    /// Validates the input, returning every problem found (not just the first).
    pub fn validate(self) -> Result<NewBook, Vec<String>> {
        let mut errors = Vec::new();

        let title = required("title", self.title, &mut errors);
        let author = required("author", self.author, &mut errors);

        if let Some(year) = self.year {
            if !(1..=9999).contains(&year) {
                errors.push("year must be between 1 and 9999".to_string());
            }
        }

        let isbn = match self.isbn.map(|s| s.trim().to_string()) {
            None => None,
            Some(s) if s.is_empty() => None,
            Some(s) => match normalise_isbn(&s) {
                Some(clean) => Some(clean),
                None => {
                    errors.push("isbn must be a valid ISBN-10 or ISBN-13".to_string());
                    None
                }
            },
        };

        match (title, author) {
            (Some(title), Some(author)) if errors.is_empty() => Ok(NewBook {
                title,
                author,
                year: self.year,
                isbn,
            }),
            _ => Err(errors),
        }
    }
}

fn required(field: &str, value: Option<String>, errors: &mut Vec<String>) -> Option<String> {
    let trimmed = value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    if trimmed.is_none() {
        errors.push(format!("{field} is required"));
    }
    trimmed
}

/// Returns the ISBN with separators removed if it is a well-formed
/// ISBN-10 or ISBN-13 (structure only; the check digit is not verified).
fn normalise_isbn(raw: &str) -> Option<String> {
    let clean: String = raw
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let valid = match clean.len() {
        10 => {
            let (body, check) = clean.split_at(9);
            body.chars().all(|c| c.is_ascii_digit())
                && check.chars().all(|c| c.is_ascii_digit() || c == 'X')
        }
        13 => clean.chars().all(|c| c.is_ascii_digit()),
        _ => false,
    };
    valid.then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: Option<&str>, author: Option<&str>) -> BookInput {
        BookInput {
            title: title.map(String::from),
            author: author.map(String::from),
            year: None,
            isbn: None,
        }
    }

    #[test]
    fn accepts_minimal_valid_input_and_trims() {
        let book = input(Some("  Dune "), Some("Frank Herbert")).validate().unwrap();
        assert_eq!(book.title, "Dune");
        assert_eq!(book.author, "Frank Herbert");
        assert_eq!(book.year, None);
        assert_eq!(book.isbn, None);
    }

    #[test]
    fn reports_missing_and_blank_required_fields() {
        let errors = input(None, Some("   ")).validate().unwrap_err();
        assert_eq!(errors, vec!["title is required", "author is required"]);
    }

    #[test]
    fn rejects_out_of_range_year() {
        let mut i = input(Some("T"), Some("A"));
        i.year = Some(0);
        assert!(i.validate().unwrap_err()[0].contains("year"));
    }

    #[test]
    fn normalises_valid_isbns() {
        assert_eq!(normalise_isbn("0-306-40615-2").as_deref(), Some("0306406152"));
        assert_eq!(normalise_isbn("030640615x").as_deref(), Some("030640615X"));
        assert_eq!(
            normalise_isbn("978-0-306-40615-7").as_deref(),
            Some("9780306406157")
        );
    }

    #[test]
    fn rejects_malformed_isbns() {
        assert_eq!(normalise_isbn("12345"), None);
        assert_eq!(normalise_isbn("abcdefghij"), None);
        assert_eq!(normalise_isbn("030640615Y"), None);
    }
}
