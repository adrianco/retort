use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Book not found")]
    NotFound,

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Database error")]
    DatabaseError,
}

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match self {
            AppError::NotFound => (axum::http::StatusCode::NOT_FOUND, self.to_string()),
            AppError::ValidationError(msg) => (axum::http::StatusCode::BAD_REQUEST, msg),
            AppError::DatabaseError => (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "Database error".to_string(),
            ),
        };
        (status, axum::Json(serde_json::json!({"error": message}))).into_response()
    }
}
