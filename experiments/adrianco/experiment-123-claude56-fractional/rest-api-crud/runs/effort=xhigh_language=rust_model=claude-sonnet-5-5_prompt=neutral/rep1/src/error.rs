//! API error type and its mapping to JSON HTTP responses.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::db::DbError;

/// Every failure a handler can produce. Each variant maps to a fixed HTTP
/// status and a JSON body of the form `{"error": "...", "details": [...]}`
/// (`details` is only present for validation failures).
#[derive(Debug, PartialEq)]
pub enum ApiError {
    /// 400 – malformed request (bad JSON, bad id, bad query string).
    BadRequest(String),
    /// 400 – well-formed JSON that fails the field rules; one message per problem.
    Validation(Vec<String>),
    /// 404 – the resource (or route) does not exist.
    NotFound(String),
    /// 405 – the route exists but not for this method.
    MethodNotAllowed,
    /// 413 – request body exceeds the configured limit.
    PayloadTooLarge,
    /// 500 – unexpected failure; the cause is logged, never sent to the client.
    Internal,
    /// 503 – a dependency (the database) is unavailable.
    Unavailable,
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::BadRequest(_) | ApiError::Validation(_) => StatusCode::BAD_REQUEST,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            ApiError::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            ApiError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = match self {
            ApiError::BadRequest(msg) | ApiError::NotFound(msg) => json!({ "error": msg }),
            ApiError::Validation(details) => {
                json!({ "error": "validation failed", "details": details })
            }
            ApiError::MethodNotAllowed => json!({ "error": "method not allowed" }),
            ApiError::PayloadTooLarge => json!({ "error": "request body too large" }),
            ApiError::Internal => json!({ "error": "internal server error" }),
            ApiError::Unavailable => json!({ "error": "service unavailable" }),
        };
        (status, Json(body)).into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(err: DbError) -> Self {
        // Keep the real cause in the server log only.
        eprintln!("database error: {err}");
        ApiError::Internal
    }
}
