use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::model::FieldErrors;

/// Any failure a handler can report. Always rendered as `{"error": ...}`.
#[derive(Debug)]
pub enum ApiError {
    /// The request could not be understood.
    BadRequest(StatusCode, String),
    /// The request was well formed but broke validation rules.
    Validation(FieldErrors),
    BookNotFound(i64),
    /// Details are logged, not sent to the client.
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::BadRequest(status, message) => (status, json!({ "error": message })),
            Self::Validation(fields) => (
                StatusCode::BAD_REQUEST,
                json!({ "error": "validation failed", "fields": fields }),
            ),
            Self::BookNotFound(id) => (
                StatusCode::NOT_FOUND,
                json!({ "error": format!("book {id} not found") }),
            ),
            Self::Internal(detail) => {
                eprintln!("internal error: {detail}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "internal server error" }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<JsonRejection> for ApiError {
    fn from(e: JsonRejection) -> Self {
        // Wrongly typed fields get the same status as other invalid input;
        // 415 and 413 are kept as they are.
        let status = match e.status() {
            StatusCode::UNPROCESSABLE_ENTITY => StatusCode::BAD_REQUEST,
            other => other,
        };
        Self::BadRequest(status, e.body_text())
    }
}

impl From<PathRejection> for ApiError {
    fn from(_: PathRejection) -> Self {
        Self::BadRequest(StatusCode::BAD_REQUEST, "book id must be an integer".into())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(e: QueryRejection) -> Self {
        Self::BadRequest(e.status(), e.body_text())
    }
}
