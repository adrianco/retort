//! Book data types and input validation.

use serde::{Deserialize, Serialize};

pub const MIN_YEAR: i64 = 1;
pub const MAX_YEAR: i64 = 9999;

/// A book as stored and returned by the API.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// Raw JSON body for create/update. Fields are optional at the serde level so
/// that missing values produce validation errors instead of parse errors.
#[derive(Debug, Deserialize)]
pub struct BookPayload {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// A validated book, ready to be persisted.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// One human-readable message per invalid field.
#[derive(Debug, PartialEq)]
pub struct ValidationErrors(pub Vec<String>);

impl BookPayload {
    pub fn validate(self) -> Result<NewBook, ValidationErrors> {
        let mut errors = Vec::new();

        let title = required("title", self.title, &mut errors);
        let author = required("author", self.author, &mut errors);

        let year = match self.year {
            Some(y) if !(MIN_YEAR..=MAX_YEAR).contains(&y) => {
                errors.push(format!("year must be between {MIN_YEAR} and {MAX_YEAR}"));
                None
            }
            other => other,
        };

        let isbn = match trimmed_non_empty(self.isbn) {
            None => None,
            Some(raw) => match normalize_isbn(&raw) {
                Some(normalized) => Some(normalized),
                None => {
                    errors.push("isbn must be a valid ISBN-10 or ISBN-13".to_string());
                    None
                }
            },
        };

        match (title, author, errors.is_empty()) {
            (Some(title), Some(author), true) => Ok(NewBook {
                title,
                author,
                year,
                isbn,
            }),
            _ => Err(ValidationErrors(errors)),
        }
    }
}

fn trimmed_non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn required(field: &str, value: Option<String>, errors: &mut Vec<String>) -> Option<String> {
    match trimmed_non_empty(value) {
        Some(v) => Some(v),
        None => {
            errors.push(format!("{field} is required"));
            None
        }
    }
}

/// Strips hyphens/spaces and returns the canonical form if the ISBN is valid
/// (correct length and checksum). ISBN-10 check character may be `X`.
pub fn normalize_isbn(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect::<String>()
        .to_ascii_uppercase();
    if is_valid_isbn10(&cleaned) || is_valid_isbn13(&cleaned) {
        Some(cleaned)
    } else {
        None
    }
}

fn is_valid_isbn10(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let value = match c {
            '0'..='9' => c.to_digit(10).unwrap_or(0),
            'X' if i == 9 => 10,
            _ => return false,
        };
        sum += (10 - i as u32) * value;
    }
    sum % 11 == 0
}

fn is_valid_isbn13(s: &str) -> bool {
    if s.len() != 13 || !s.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let sum: u32 = s
        .chars()
        .enumerate()
        .map(|(i, c)| c.to_digit(10).unwrap_or(0) * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    sum % 10 == 0
}
