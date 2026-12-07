use serde::{Deserialize, Serialize};

/// A book as stored and returned by the API.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Raw request body. Every field is optional so that missing fields produce
/// validation errors instead of opaque deserialization failures.
#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub isbn: Option<String>,
}

/// A request body that has passed validation and is ready to persist.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Validates and normalizes a raw input. Returns every problem found, not just the first.
pub fn validate(input: BookInput) -> Result<ValidBook, Vec<String>> {
    let mut errors = Vec::new();

    let title = required(input.title, "title", &mut errors);
    let author = required(input.author, "author", &mut errors);

    let year = match input.year {
        None => None,
        Some(y) if (1..=9999).contains(&y) => Some(y as i32),
        Some(_) => {
            errors.push("year must be between 1 and 9999".to_string());
            None
        }
    };

    let isbn = match input.isbn {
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
        (Some(title), Some(author), true) => Ok(ValidBook {
            title,
            author,
            year,
            isbn,
        }),
        _ => Err(errors),
    }
}

fn required(value: Option<String>, field: &str, errors: &mut Vec<String>) -> Option<String> {
    match value.map(|v| v.trim().to_string()) {
        Some(v) if !v.is_empty() => Some(v),
        _ => {
            errors.push(format!("{field} is required"));
            None
        }
    }
}

/// Strips hyphens and spaces, upper-cases, and checks the ISBN-10 or ISBN-13
/// checksum. Returns the canonical form (no separators) when valid.
pub fn normalize_isbn(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();

    let valid = match cleaned.len() {
        10 => is_valid_isbn10(&cleaned),
        13 => is_valid_isbn13(&cleaned),
        _ => false,
    };
    valid.then_some(cleaned)
}

fn is_valid_isbn10(s: &str) -> bool {
    let mut sum = 0u32;
    for (i, b) in s.bytes().enumerate() {
        let value = match (i, b) {
            (9, b'X') => 10,
            (_, b'0'..=b'9') => (b - b'0') as u32,
            _ => return false,
        };
        sum += value * (10 - i as u32);
    }
    sum % 11 == 0
}

fn is_valid_isbn13(s: &str) -> bool {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let sum: u32 = s
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let d = (b - b'0') as u32;
            if i % 2 == 0 { d } else { 3 * d }
        })
        .sum();
    sum % 10 == 0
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
    fn accepts_minimal_valid_book_and_trims_fields() {
        let v = validate(input(Some("  Dune "), Some(" Frank Herbert "))).unwrap();
        assert_eq!(v.title, "Dune");
        assert_eq!(v.author, "Frank Herbert");
        assert_eq!(v.year, None);
        assert_eq!(v.isbn, None);
    }

    #[test]
    fn reports_all_missing_required_fields() {
        let errors = validate(input(Some("   "), None)).unwrap_err();
        assert_eq!(errors, vec!["title is required", "author is required"]);
    }

    #[test]
    fn rejects_out_of_range_year() {
        let mut i = input(Some("T"), Some("A"));
        i.year = Some(0);
        let errors = validate(i).unwrap_err();
        assert_eq!(errors, vec!["year must be between 1 and 9999"]);
    }

    #[test]
    fn accepts_valid_isbn13_and_strips_hyphens() {
        assert_eq!(
            normalize_isbn("978-0-306-40615-7").as_deref(),
            Some("9780306406157")
        );
    }

    #[test]
    fn accepts_valid_isbn10_with_x_check_digit() {
        // 0-8044-2957-X is a commonly cited valid ISBN-10.
        assert_eq!(normalize_isbn("0-8044-2957-x").as_deref(), Some("080442957X"));
    }

    #[test]
    fn rejects_bad_checksum_and_bad_shape() {
        assert_eq!(normalize_isbn("978-0-306-40615-8"), None);
        assert_eq!(normalize_isbn("12345"), None);
        assert_eq!(normalize_isbn("abcdefghij"), None);
    }
}
