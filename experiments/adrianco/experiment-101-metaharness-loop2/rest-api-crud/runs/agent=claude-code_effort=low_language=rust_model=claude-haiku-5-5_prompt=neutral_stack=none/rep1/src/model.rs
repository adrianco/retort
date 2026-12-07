use serde::{Deserialize, Serialize};

/// A stored book.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Raw request body for create/update. Every field is optional here so that
/// validation (not serde) produces the error messages for missing fields.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// A validated, normalised book ready to be persisted.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

const MIN_YEAR: i32 = 0;
const MAX_YEAR: i32 = 9999;

/// Validates and normalises input. Returns all problems found, not just the first.
pub fn validate(input: BookInput) -> Result<NewBook, Vec<String>> {
    let mut errors = Vec::new();

    let title = required_text("title", input.title, &mut errors);
    let author = required_text("author", input.author, &mut errors);

    if let Some(y) = input.year {
        if !(MIN_YEAR..=MAX_YEAR).contains(&y) {
            errors.push(format!("year must be between {MIN_YEAR} and {MAX_YEAR}"));
        }
    }

    let isbn = input
        .isbn
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if errors.is_empty() {
        Ok(NewBook {
            title: title.unwrap_or_default(),
            author: author.unwrap_or_default(),
            year: input.year,
            isbn,
        })
    } else {
        Err(errors)
    }
}

fn required_text(field: &str, value: Option<String>, errors: &mut Vec<String>) -> Option<String> {
    match value.map(|v| v.trim().to_string()) {
        Some(v) if !v.is_empty() => Some(v),
        _ => {
            errors.push(format!("{field} is required"));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: Option<&str>, author: Option<&str>) -> BookInput {
        BookInput {
            title: title.map(String::from),
            author: author.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn accepts_valid_book_and_trims_whitespace() {
        let book = validate(input(Some("  Dune "), Some(" Frank Herbert"))).unwrap();
        assert_eq!(book.title, "Dune");
        assert_eq!(book.author, "Frank Herbert");
    }

    #[test]
    fn reports_missing_title_and_author() {
        let errs = validate(input(None, None)).unwrap_err();
        assert_eq!(errs, vec!["title is required", "author is required"]);
    }

    #[test]
    fn rejects_blank_title() {
        let errs = validate(input(Some("   "), Some("A"))).unwrap_err();
        assert_eq!(errs, vec!["title is required"]);
    }

    #[test]
    fn rejects_out_of_range_year() {
        let mut i = input(Some("T"), Some("A"));
        i.year = Some(-5);
        assert!(validate(i).is_err());
    }

    #[test]
    fn empty_isbn_becomes_none() {
        let mut i = input(Some("T"), Some("A"));
        i.isbn = Some("  ".into());
        assert_eq!(validate(i).unwrap().isbn, None);
    }
}
