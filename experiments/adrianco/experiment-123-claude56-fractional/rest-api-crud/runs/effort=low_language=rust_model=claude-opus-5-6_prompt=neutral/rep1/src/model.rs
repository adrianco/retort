use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Request body for create and update, before validation.
#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// Validated, trimmed book fields.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

impl BookInput {
    /// Trim fields and check the required ones; a blank ISBN counts as absent.
    pub fn validate(self) -> Result<NewBook, String> {
        let title = non_blank(self.title);
        let author = non_blank(self.author);
        match (title, author) {
            (Some(title), Some(author)) => Ok(NewBook {
                title,
                author,
                year: self.year,
                isbn: non_blank(self.isbn),
            }),
            (None, Some(_)) => Err("title is required".into()),
            (Some(_), None) => Err("author is required".into()),
            (None, None) => Err("title and author are required".into()),
        }
    }
}

fn non_blank(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(title: Option<&str>, author: Option<&str>) -> BookInput {
        BookInput {
            title: title.map(Into::into),
            author: author.map(Into::into),
            year: None,
            isbn: Some("  ".into()),
        }
    }

    #[test]
    fn trims_fields_and_drops_blank_isbn() {
        let book = input(Some(" Dune "), Some(" Frank Herbert"))
            .validate()
            .unwrap();
        assert_eq!(book.title, "Dune");
        assert_eq!(book.author, "Frank Herbert");
        assert_eq!(book.isbn, None);
    }

    #[test]
    fn reports_each_missing_field() {
        assert_eq!(
            input(None, Some("A")).validate().unwrap_err(),
            "title is required"
        );
        assert_eq!(
            input(Some("T"), Some(" ")).validate().unwrap_err(),
            "author is required"
        );
        assert_eq!(
            input(None, None).validate().unwrap_err(),
            "title and author are required"
        );
    }
}
