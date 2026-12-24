//! Book data types and request-body validation.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::ApiError;

/// Maximum length (in characters) of `title` and `author`.
pub const MAX_TEXT_LEN: usize = 500;
/// Maximum length (in characters) of `isbn`.
pub const MAX_ISBN_LEN: usize = 32;
/// Accepted range for `year`.
pub const YEAR_RANGE: std::ops::RangeInclusive<i64> = 0..=9999;

/// A stored book, exactly as it is serialised in responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// A validated, normalised request payload for creating or replacing a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookInput {
    pub title: String,
    pub author: String,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Parse and validate a raw request body.
    ///
    /// * malformed JSON or a non-object body  -> `ApiError::BadRequest`
    /// * field-level problems (all reported)  -> `ApiError::Validation`
    pub fn from_json(body: &[u8]) -> Result<Self, ApiError> {
        let value: Value = serde_json::from_slice(body)
            .map_err(|e| ApiError::BadRequest(format!("invalid JSON body: {e}")))?;
        let Value::Object(map) = value else {
            return Err(ApiError::BadRequest(
                "request body must be a JSON object".to_string(),
            ));
        };
        Self::from_object(&map).map_err(ApiError::Validation)
    }

    /// Validate the fields of a JSON object, collecting every problem found.
    pub fn from_object(map: &Map<String, Value>) -> Result<Self, Vec<String>> {
        let mut problems = Vec::new();

        let title = required_text(map, "title", &mut problems);
        let author = required_text(map, "author", &mut problems);
        let year = optional_year(map, &mut problems);
        let isbn = optional_isbn(map, &mut problems);

        match (title, author) {
            (Some(title), Some(author)) if problems.is_empty() => Ok(BookInput {
                title,
                author,
                year,
                isbn,
            }),
            _ => Err(problems),
        }
    }
}

/// A required, non-blank string of at most `MAX_TEXT_LEN` characters (trimmed).
fn required_text(
    map: &Map<String, Value>,
    field: &str,
    problems: &mut Vec<String>,
) -> Option<String> {
    match map.get(field) {
        None | Some(Value::Null) => {
            problems.push(format!("{field} is required"));
            None
        }
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                problems.push(format!("{field} must not be empty"));
                None
            } else if trimmed.chars().count() > MAX_TEXT_LEN {
                problems.push(format!("{field} must be at most {MAX_TEXT_LEN} characters"));
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(_) => {
            problems.push(format!("{field} must be a string"));
            None
        }
    }
}

/// An optional integer year within `YEAR_RANGE`; `null`/absent means "unknown".
fn optional_year(map: &Map<String, Value>, problems: &mut Vec<String>) -> Option<i64> {
    match map.get("year") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => match n.as_i64() {
            Some(y) if YEAR_RANGE.contains(&y) => Some(y),
            Some(_) => {
                problems.push(format!(
                    "year must be between {} and {}",
                    YEAR_RANGE.start(),
                    YEAR_RANGE.end()
                ));
                None
            }
            None => {
                problems.push("year must be an integer".to_string());
                None
            }
        },
        Some(_) => {
            problems.push("year must be an integer".to_string());
            None
        }
    }
}

/// An optional string of at most `MAX_ISBN_LEN` characters. Blank means "none".
/// The format is deliberately not enforced: ISBN-10, ISBN-13, hyphenated and
/// legacy identifiers are all accepted.
fn optional_isbn(map: &Map<String, Value>, problems: &mut Vec<String>) -> Option<String> {
    match map.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > MAX_ISBN_LEN {
                problems.push(format!("isbn must be at most {MAX_ISBN_LEN} characters"));
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(_) => {
            problems.push("isbn must be a string".to_string());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> Result<BookInput, ApiError> {
        BookInput::from_json(body.as_bytes())
    }

    fn details(err: ApiError) -> Vec<String> {
        match err {
            ApiError::Validation(d) => d,
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn accepts_full_payload_and_trims() {
        let input = parse(
            r#"{"title":"  Dune ","author":"Frank Herbert","year":1965,"isbn":" 978-0441013593 "}"#,
        )
        .unwrap();
        assert_eq!(
            input,
            BookInput {
                title: "Dune".into(),
                author: "Frank Herbert".into(),
                year: Some(1965),
                isbn: Some("978-0441013593".into()),
            }
        );
    }

    #[test]
    fn year_and_isbn_are_optional() {
        let input = parse(r#"{"title":"T","author":"A","year":null}"#).unwrap();
        assert_eq!(input.year, None);
        assert_eq!(input.isbn, None);
    }

    #[test]
    fn reports_every_missing_required_field() {
        let d = details(parse("{}").unwrap_err());
        assert_eq!(d, vec!["title is required", "author is required"]);
    }

    #[test]
    fn rejects_blank_and_non_string_text() {
        let d = details(parse(r#"{"title":"   ","author":42}"#).unwrap_err());
        assert_eq!(
            d,
            vec!["title must not be empty", "author must be a string"]
        );
    }

    #[test]
    fn rejects_bad_year() {
        for body in [
            r#"{"title":"T","author":"A","year":"1999"}"#,
            r#"{"title":"T","author":"A","year":1999.5}"#,
            r#"{"title":"T","author":"A","year":-1}"#,
            r#"{"title":"T","author":"A","year":10000}"#,
            r#"{"title":"T","author":"A","year":99999999999999999999}"#,
        ] {
            assert!(
                matches!(parse(body), Err(ApiError::Validation(_))),
                "should reject {body}"
            );
        }
    }

    #[test]
    fn rejects_overlong_fields() {
        let long = "x".repeat(MAX_TEXT_LEN + 1);
        let body = format!(
            r#"{{"title":"{long}","author":"A","isbn":"{}"}}"#,
            "9".repeat(MAX_ISBN_LEN + 1)
        );
        let d = details(parse(&body).unwrap_err());
        assert_eq!(d.len(), 2);
    }

    #[test]
    fn rejects_malformed_json_and_non_objects() {
        assert!(matches!(parse("{not json"), Err(ApiError::BadRequest(_))));
        assert!(matches!(parse(""), Err(ApiError::BadRequest(_))));
        assert!(matches!(parse("[1,2]"), Err(ApiError::BadRequest(_))));
        assert!(matches!(parse("\"str\""), Err(ApiError::BadRequest(_))));
    }
}
