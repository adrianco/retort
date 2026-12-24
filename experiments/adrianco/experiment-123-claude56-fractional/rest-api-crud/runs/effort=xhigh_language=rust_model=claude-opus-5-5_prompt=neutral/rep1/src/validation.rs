//! Request body parsing and validation.
//!
//! Bodies are parsed into a generic JSON value and checked field by field
//! rather than deserialized straight into a struct. That lets us report every
//! problem at once with clear, field-specific messages (e.g. "title is
//! required", "year must be an integer") and distinguish a field that is
//! absent from one that is explicitly `null` (which matters for updates).

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::error::{ApiError, FieldError};
use crate::models::{BookPatch, NewBook};

pub const MAX_TITLE_LEN: usize = 500;
pub const MAX_AUTHOR_LEN: usize = 255;
/// Earliest accepted publication year (negative years are BCE).
pub const MIN_YEAR: i64 = -9999;

type JsonObject = Map<String, Value>;

/// Parse and validate the body of `POST /books`.
///
/// `title` and `author` are required non-blank strings; `year` (integer) and
/// `isbn` (string) are optional and may be `null`.
pub fn parse_new_book(body: &[u8]) -> Result<NewBook, ApiError> {
    let obj = parse_object(body)?;
    let mut errors = Vec::new();

    let title = required(
        text_field(&obj, "title", MAX_TITLE_LEN),
        "title",
        &mut errors,
    );
    let author = required(
        text_field(&obj, "author", MAX_AUTHOR_LEN),
        "author",
        &mut errors,
    );
    let year = collect(year_field(&obj), &mut errors).flatten().flatten();
    let isbn = collect(isbn_field(&obj), &mut errors).flatten().flatten();

    match (title, author) {
        (Some(title), Some(author)) if errors.is_empty() => Ok(NewBook {
            title,
            author,
            year,
            isbn,
        }),
        _ => Err(ApiError::Validation(errors)),
    }
}

/// Parse and validate the body of `PUT /books/{id}`.
///
/// Only the fields present in the body are changed. `title` and `author`, if
/// present, must be non-blank strings. `year` and `isbn` may be set to `null`
/// to clear them. At least one known field must be present.
pub fn parse_book_patch(body: &[u8]) -> Result<BookPatch, ApiError> {
    let obj = parse_object(body)?;
    let mut errors = Vec::new();

    let patch = BookPatch {
        title: collect(text_field(&obj, "title", MAX_TITLE_LEN), &mut errors).flatten(),
        author: collect(text_field(&obj, "author", MAX_AUTHOR_LEN), &mut errors).flatten(),
        year: collect(year_field(&obj), &mut errors).flatten(),
        isbn: collect(isbn_field(&obj), &mut errors).flatten(),
    };

    if !errors.is_empty() {
        return Err(ApiError::Validation(errors));
    }
    if patch.is_empty() {
        return Err(ApiError::BadRequest(
            "request body must contain at least one of: title, author, year, isbn".into(),
        ));
    }
    Ok(patch)
}

/// True if `isbn` looks like an ISBN-10 or ISBN-13: after removing hyphens and
/// spaces it is 13 digits, or 9 digits followed by a digit or `X`.
///
/// Only the format is checked, not the check digit, so that slightly wrong
/// but plausible ISBNs from real-world catalogues are still accepted.
pub fn is_valid_isbn(isbn: &str) -> bool {
    let chars: Vec<char> = isbn.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    match chars.as_slice() {
        [body @ .., last] if chars.len() == 10 => {
            body.iter().all(char::is_ascii_digit)
                && (last.is_ascii_digit() || matches!(last, 'X' | 'x'))
        }
        digits if digits.len() == 13 => digits.iter().all(char::is_ascii_digit),
        _ => false,
    }
}

/// Latest accepted publication year: next calendar year (UTC), so that
/// announced-but-unreleased books can still be recorded.
pub fn max_year() -> i64 {
    current_year() + 1
}

/// Current calendar year in UTC.
pub fn current_year() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    year_from_days_since_epoch(secs.div_euclid(86_400))
}

/// Gregorian year for a day count relative to 1970-01-01
/// (Howard Hinnant's `civil_from_days` algorithm).
fn year_from_days_since_epoch(days: i64) -> i64 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097); // day of era [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // year of era [0, 399]
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // day of year, March-based [0, 365]
    let mp = (5 * doy + 2) / 153; // month, March-based [0, 11]
    let year = yoe + era * 400;
    if mp >= 10 { year + 1 } else { year } // January and February belong to the next year
}

fn parse_object(body: &[u8]) -> Result<JsonObject, ApiError> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Err(ApiError::BadRequest(
            "request body must be a JSON object".into(),
        ));
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(obj)) => Ok(obj),
        Ok(_) => Err(ApiError::BadRequest(
            "request body must be a JSON object".into(),
        )),
        Err(err) => Err(ApiError::BadRequest(format!(
            "request body is not valid JSON: {err}"
        ))),
    }
}

/// Record a field error (if any) and return the field's value on success.
fn collect<T>(result: Result<T, FieldError>, errors: &mut Vec<FieldError>) -> Option<T> {
    result.map_err(|err| errors.push(err)).ok()
}

/// Like [`collect`], but additionally reports an absent field as required.
fn required(
    result: Result<Option<String>, FieldError>,
    name: &str,
    errors: &mut Vec<FieldError>,
) -> Option<String> {
    match collect(result, errors) {
        Some(None) => {
            errors.push(FieldError::new(name, format!("{name} is required")));
            None
        }
        other => other.flatten(),
    }
}

/// A required text attribute. `Ok(None)` if absent; `null` is an error.
/// The value is trimmed and must be non-blank and at most `max_len` characters.
fn text_field(obj: &JsonObject, name: &str, max_len: usize) -> Result<Option<String>, FieldError> {
    match obj.get(name) {
        None => Ok(None),
        Some(Value::Null) => Err(FieldError::new(name, format!("{name} is required"))),
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Err(FieldError::new(name, format!("{name} must not be empty")))
            } else if trimmed.chars().count() > max_len {
                Err(FieldError::new(
                    name,
                    format!("{name} must be at most {max_len} characters"),
                ))
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        }
        Some(_) => Err(FieldError::new(name, format!("{name} must be a string"))),
    }
}

/// Optional `year`. `Ok(None)` if absent, `Ok(Some(None))` if `null`.
fn year_field(obj: &JsonObject) -> Result<Option<Option<i32>>, FieldError> {
    let max = max_year();
    let out_of_range =
        || FieldError::new("year", format!("year must be between {MIN_YEAR} and {max}"));
    match obj.get("year") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(year) if (MIN_YEAR..=max).contains(&year) => Ok(Some(Some(year as i32))),
            Some(_) => Err(out_of_range()),
            None if n.is_u64() => Err(out_of_range()),
            None => Err(FieldError::new("year", "year must be an integer")),
        },
        Some(_) => Err(FieldError::new("year", "year must be an integer")),
    }
}

/// Optional `isbn`. `Ok(None)` if absent, `Ok(Some(None))` if `null` or blank.
fn isbn_field(obj: &JsonObject) -> Result<Option<Option<String>>, FieldError> {
    match obj.get("isbn") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(Some(None))
            } else if is_valid_isbn(trimmed) {
                Ok(Some(Some(trimmed.to_owned())))
            } else {
                Err(FieldError::new(
                    "isbn",
                    "isbn must be a valid ISBN-10 or ISBN-13 (digits, optionally separated by hyphens or spaces)",
                ))
            }
        }
        Some(_) => Err(FieldError::new("isbn", "isbn must be a string")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validation_errors(result: Result<impl std::fmt::Debug, ApiError>) -> Vec<FieldError> {
        match result {
            Err(ApiError::Validation(errors)) => errors,
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    fn fields(errors: &[FieldError]) -> Vec<&str> {
        errors.iter().map(|e| e.field.as_str()).collect()
    }

    #[test]
    fn new_book_accepts_full_and_minimal_bodies() {
        let full = parse_new_book(
            br#"{"title":"  Dune ","author":"Frank Herbert","year":1965,"isbn":"978-0-441-01359-3"}"#,
        )
        .unwrap();
        assert_eq!(
            full,
            NewBook {
                title: "Dune".into(),
                author: "Frank Herbert".into(),
                year: Some(1965),
                isbn: Some("978-0-441-01359-3".into()),
            }
        );

        let minimal = parse_new_book(br#"{"title":"Dune","author":"Frank Herbert"}"#).unwrap();
        assert_eq!(minimal.year, None);
        assert_eq!(minimal.isbn, None);

        let nulls =
            parse_new_book(br#"{"title":"Dune","author":"F","year":null,"isbn":""}"#).unwrap();
        assert_eq!((nulls.year, nulls.isbn), (None, None));
    }

    #[test]
    fn new_book_requires_title_and_author() {
        let errors = validation_errors(parse_new_book(br#"{}"#));
        assert_eq!(fields(&errors), ["title", "author"]);
        assert_eq!(errors[0].message, "title is required");

        let errors = validation_errors(parse_new_book(br#"{"title":null,"author":"   "}"#));
        assert_eq!(errors[0].message, "title is required");
        assert_eq!(errors[1].message, "author must not be empty");

        let errors = validation_errors(parse_new_book(br#"{"title":42,"author":["x"]}"#));
        assert_eq!(errors[0].message, "title must be a string");
        assert_eq!(errors[1].message, "author must be a string");
    }

    #[test]
    fn new_book_reports_every_invalid_field_at_once() {
        let errors = validation_errors(parse_new_book(
            br#"{"title":"","year":"1965","isbn":"not-an-isbn"}"#,
        ));
        assert_eq!(fields(&errors), ["title", "author", "year", "isbn"]);
    }

    #[test]
    fn text_length_limits_are_enforced() {
        let long_title = "x".repeat(MAX_TITLE_LEN + 1);
        let body = serde_json::json!({ "title": long_title, "author": "A" }).to_string();
        let errors = validation_errors(parse_new_book(body.as_bytes()));
        assert_eq!(
            errors[0].message,
            format!("title must be at most {MAX_TITLE_LEN} characters")
        );

        // Limits count characters, not bytes.
        let unicode_title = "é".repeat(MAX_TITLE_LEN);
        let body = serde_json::json!({ "title": unicode_title, "author": "A" }).to_string();
        assert!(parse_new_book(body.as_bytes()).is_ok());
    }

    #[test]
    fn year_must_be_an_integer_in_range() {
        let parse_year = |year: &str| {
            parse_new_book(format!(r#"{{"title":"T","author":"A","year":{year}}}"#).as_bytes())
        };
        assert_eq!(parse_year("1999").unwrap().year, Some(1999));
        assert_eq!(parse_year("-800").unwrap().year, Some(-800));
        assert_eq!(
            parse_year(&max_year().to_string()).unwrap().year,
            Some(max_year() as i32)
        );

        for bad in ["1999.5", r#""1999""#, "true", "[1999]"] {
            let errors = validation_errors(parse_year(bad));
            assert_eq!(errors[0].message, "year must be an integer", "input {bad}");
        }
        for bad in [
            (max_year() + 1).to_string(),
            "-10000".into(),
            "18446744073709551615".into(),
        ] {
            let errors = validation_errors(parse_year(&bad));
            assert!(
                errors[0].message.starts_with("year must be between"),
                "input {bad}"
            );
        }
    }

    #[test]
    fn isbn_format_validation() {
        for good in [
            "0441013597",
            "044101359X",
            "0-441-01359-x",
            "9780441013593",
            "978 0 441 01359 3",
        ] {
            assert!(is_valid_isbn(good), "{good} should be valid");
        }
        for bad in [
            "",
            "123",
            "97804410135930",
            "X441013597",
            "978044101359X",
            "abcdefghij",
        ] {
            assert!(!is_valid_isbn(bad), "{bad} should be invalid");
        }
        let errors = validation_errors(parse_new_book(
            br#"{"title":"T","author":"A","isbn":9780441013593}"#,
        ));
        assert_eq!(errors[0].message, "isbn must be a string");
    }

    #[test]
    fn malformed_bodies_are_bad_requests() {
        for body in [
            &b""[..],
            b"   ",
            b"{not json",
            b"[]",
            b"\"a string\"",
            b"null",
        ] {
            match parse_new_book(body) {
                Err(ApiError::BadRequest(_)) => {}
                other => panic!(
                    "expected BadRequest for {:?}, got {other:?}",
                    String::from_utf8_lossy(body)
                ),
            }
        }
    }

    #[test]
    fn patch_distinguishes_absent_null_and_values() {
        let patch = parse_book_patch(br#"{"title":"New","year":null}"#).unwrap();
        assert_eq!(
            patch,
            BookPatch {
                title: Some("New".into()),
                author: None,
                year: Some(None),
                isbn: None
            }
        );

        let patch = parse_book_patch(br#"{"isbn":"9780441013593","year":2001}"#).unwrap();
        assert_eq!(patch.isbn, Some(Some("9780441013593".into())));
        assert_eq!(patch.year, Some(Some(2001)));
    }

    #[test]
    fn patch_rejects_invalid_or_empty_updates() {
        let errors = validation_errors(parse_book_patch(br#"{"title":"","author":null}"#));
        assert_eq!(fields(&errors), ["title", "author"]);

        assert!(matches!(
            parse_book_patch(br#"{}"#),
            Err(ApiError::BadRequest(_))
        ));
        assert!(matches!(
            parse_book_patch(br#"{"unknown":1}"#),
            Err(ApiError::BadRequest(_))
        ));
    }

    #[test]
    fn year_calculation_matches_known_dates() {
        assert_eq!(year_from_days_since_epoch(0), 1970); // 1970-01-01
        assert_eq!(year_from_days_since_epoch(-1), 1969); // 1969-12-31
        assert_eq!(year_from_days_since_epoch(10_956), 1999); // 1999-12-31
        assert_eq!(year_from_days_since_epoch(10_957), 2000); // 2000-01-01
        assert_eq!(year_from_days_since_epoch(11_016), 2000); // 2000-02-29
        assert_eq!(year_from_days_since_epoch(19_722), 2023); // 2023-12-31
        assert_eq!(year_from_days_since_epoch(19_723), 2024); // 2024-01-01
        assert!(current_year() >= 2024);
    }
}
