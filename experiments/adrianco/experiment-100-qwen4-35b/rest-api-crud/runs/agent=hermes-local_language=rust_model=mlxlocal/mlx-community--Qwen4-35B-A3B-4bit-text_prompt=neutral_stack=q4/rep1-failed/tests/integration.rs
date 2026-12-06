//! Integration tests for the Book API HTTP endpoints.
//!
//! These tests exercise the full request/response cycle against an in-memory
//! SQLite database, without binding a real network port.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use book_api::create_app;
use book_api::db::Database;
use book_api::handlers::AppState;

/// Build a fresh app wired to a brand-new in-memory database.
fn spawn_app() -> axum::Router {
    let db = Database::new(":memory:").unwrap();
    let state = AppState {
        db: std::sync::Arc::new(db),
    };
    create_app(state)
}

/// Send a request through the router and return (status, body-as-string).
async fn send(
    app: axum::Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(body) = body {
        builder = builder.header("content-type", "application/json").body(Body::from(body));
    } else {
        builder = builder.body(Body::empty());
    }

    let response = app.oneshot(builder.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let body_str = String::from_utf8(bytes.to_vec()).unwrap();
    (status, body_str)
}

#[tokio::test]
async fn health_check_returns_ok() {
    let app = spawn_app();
    let (status, body) = send(app, "GET", "/health", None).await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("ok"));
}

#[tokio::test]
async fn create_and_fetch_book() {
    let app = spawn_app();

    let new_book = serde_json::json!({
        "title": "The Pragmatic Programmer",
        "author": "Andrew Hunt",
        "year": 1999,
        "isbn": "978-0201616224"
    });

    // Create
    let (status, body) = send(
        app.clone(),
        "POST",
        "/books",
        Some(&new_book.to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let created: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(created["title"], "The Pragmatic Programmer");
    assert_eq!(created["author"], "Andrew Hunt");
    let id = created["id"].as_i64().unwrap();

    // Fetch
    let (status, body) = send(app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    let fetched: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(fetched["title"], "The Pragmatic Programmer");
}

#[tokio::test]
async fn list_books_with_author_filter() {
    let app = spawn_app();

    // Create two books by different authors
    let book1 = serde_json::json!({"title": "Book A", "author": "Alice"});
    let book2 = serde_json::json!({"title": "Book B", "author": "Bob"});

    send(app.clone(), "POST", "/books", Some(&book1.to_string())).await;
    send(app.clone(), "POST", "/books", Some(&book2.to_string())).await;

    // List all
    let (status, body) = send(app.clone(), "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    let books: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
    assert_eq!(books.len(), 2);

    // Filter by author
    let (status, body) = send(app, "GET", "/books?author=Alice", None).await;
    assert_eq!(status, StatusCode::OK);
    let books: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0]["author"], "Alice");
}

#[tokio::test]
async fn update_book() {
    let app = spawn_app();

    let new_book = serde_json::json!({"title": "Original", "author": "Original Author"});
    let (_, body) = send(app.clone(), "POST", "/books", Some(&new_book.to_string())).await;
    let created: serde_json::Value = serde_json::from_str(&body).unwrap();
    let id = created["id"].as_i64().unwrap();

    let update = serde_json::json!({"title": "Updated", "author": "Updated Author"});
    let (status, body) = send(
        app,
        "PUT",
        &format!("/books/{id}"),
        Some(&update.to_string()),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let updated: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(updated["title"], "Updated");
    assert_eq!(updated["author"], "Updated Author");
}

#[tokio::test]
async fn delete_book() {
    let app = spawn_app();

    let new_book = serde_json::json!({"title": "ToDelete", "author": "Someone"});
    let (_, body) = send(app.clone(), "POST", "/books", Some(&new_book.to_string())).await;
    let created: serde_json::Value = serde_json::from_str(&body).unwrap();
    let id = created["id"].as_i64().unwrap();

    let (status, _) = send(app.clone(), "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);

    // Should be gone
    let (status, _) = send(app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_book_missing_title_returns_400() {
    let app = spawn_app();

    let missing_title = serde_json::json!({"author": "Some Author"});
    let (status, body) = send(
        app,
        "POST",
        "/books",
        Some(&missing_title.to_string()),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("title"));
}

#[tokio::test]
async fn get_nonexistent_book_returns_404() {
    let app = spawn_app();
    let (status, _) = send(app, "GET", "/books/9999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}