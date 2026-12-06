//! Data types for books and request payloads.

use serde::{Deserialize, Serialize};

/// A book row as stored in SQLite and returned by the API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// The JSON payload accepted by `POST /books` and `PUT /books/{id}`.
///
/// Every field is optional at the deserialization level so that missing or
/// empty required fields can be reported with a clear 400 message instead of
/// a generic JSON rejection.
#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}

/// A validated, normalized book ready to be persisted.
#[derive(Debug, Clone)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub year: Option<i32>,
    pub isbn: Option<String>,
}
