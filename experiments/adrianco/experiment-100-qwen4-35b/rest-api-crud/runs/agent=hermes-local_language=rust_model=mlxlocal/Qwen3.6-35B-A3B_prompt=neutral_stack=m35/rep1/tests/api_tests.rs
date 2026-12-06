use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::json;
use sqlx::SqlitePool;
use std::sync::Arc;
use tower::ServiceExt;

use book_api::db;
use book_api::routes;

async fn setup() -> (Router, SqlitePool) {
    let database_url = "sqlite::memory:";
    let pool = db::create_pool(database_url)
        .await
        .expect("Failed to create pool");

    let app = routes::create_router(Arc::new(pool.clone()));

    (app, pool)
}

#[derive(serde::Deserialize, Debug)]
struct Book {
    id: i64,
    title: String,
    author: String,
    year: i64,
    isbn: Option<String>,
    created_at: Option<String>,
}

async fn make_request(app: Router, request: Request<Body>) -> (StatusCode, serde_json::Value) {
    let response = app
        .oneshot(request)
        .await
        .expect("Request failed");

    let status = response.status();
    let body_bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("Failed to read body");

    let body: serde_json::Value =
        serde_json::from_slice(&body_bytes).unwrap_or_else(|_| json!({}));

    (status, body)
}

async fn create_book(app: &Router, title: &str, author: &str) -> Book {
    let body = json!({
        "title": title,
        "author": author,
        "year": 2024,
        "isbn": "978-0-00-000000-0"
    });

    let request = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app.clone(), request).await;
    assert_eq!(status, StatusCode::CREATED);
    serde_json::from_value(body).expect("Failed to parse book")
}

#[tokio::test]
async fn test_health_check() {
    let (app, _pool) = setup().await;

    let request = Request::builder()
        .method("GET")
        .uri("/health")
        .body(Body::empty())
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "healthy");
}

#[tokio::test]
async fn test_create_book() {
    let (app, _pool) = setup().await;

    let body = json!({
        "title": "The Rust Programming Language",
        "author": "Steve Klabnik",
        "year": 2024,
        "isbn": "978-1-71-851055-3"
    });

    let request = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::CREATED);
    let book: Book = serde_json::from_value(body).expect("Failed to parse book");
    assert_eq!(book.title, "The Rust Programming Language");
    assert_eq!(book.author, "Steve Klabnik");
    assert_eq!(book.year, 2024);
    assert_eq!(book.isbn, Some("978-1-71-851055-3".to_string()));
    assert!(book.id > 0);
}

#[tokio::test]
async fn test_create_book_missing_title() {
    let (app, _pool) = setup().await;

    let body = json!({
        "author": "Some Author",
        "year": 2024
    });

    let request = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "title is required");
}

#[tokio::test]
async fn test_create_book_missing_author() {
    let (app, _pool) = setup().await;

    let body = json!({
        "title": "Some Book",
        "year": 2024
    });

    let request = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "author is required");
}

#[tokio::test]
async fn test_list_books() {
    let (app, _pool) = setup().await;

    create_book(&app, "Book One", "Author A").await;
    create_book(&app, "Book Two", "Author B").await;
    create_book(&app, "Book Three", "Author A").await;

    let request = Request::builder()
        .method("GET")
        .uri("/books")
        .body(Body::empty())
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let books: Vec<Book> = serde_json::from_value(body).expect("Failed to parse books");
    assert_eq!(books.len(), 3);
}

#[tokio::test]
async fn test_list_books_filter_by_author() {
    let (app, _pool) = setup().await;

    create_book(&app, "Book One", "Author A").await;
    create_book(&app, "Book Two", "Author B").await;
    create_book(&app, "Book Three", "Author A").await;

    let request = Request::builder()
        .method("GET")
        .uri("/books?author=Author%20A")
        .body(Body::empty())
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let books: Vec<Book> = serde_json::from_value(body).expect("Failed to parse books");
    assert_eq!(books.len(), 2);
    for book in &books {
        assert_eq!(book.author, "Author A");
    }
}

#[tokio::test]
async fn test_get_book() {
    let (app, _pool) = setup().await;

    let book = create_book(&app, "Get This Book", "Test Author").await;

    let request = Request::builder()
        .method("GET")
        .uri(&format!("/books/{}", book.id))
        .body(Body::empty())
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let retrieved: Book = serde_json::from_value(body).expect("Failed to parse book");
    assert_eq!(retrieved.id, book.id);
    assert_eq!(retrieved.title, "Get This Book");
    assert_eq!(retrieved.author, "Test Author");
}

#[tokio::test]
async fn test_get_book_not_found() {
    let (app, _pool) = setup().await;

    let request = Request::builder()
        .method("GET")
        .uri("/books/9999")
        .body(Body::empty())
        .unwrap();

    let (status, _body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_update_book() {
    let (app, _pool) = setup().await;

    let book = create_book(&app, "Original Title", "Original Author").await;

    let body = json!({
        "title": "Updated Title",
        "author": "Updated Author",
        "year": 2025,
        "isbn": "978-1-71-851055-4"
    });

    let request = Request::builder()
        .method("PUT")
        .uri(&format!("/books/{}", book.id))
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let updated: Book = serde_json::from_value(body).expect("Failed to parse book");
    assert_eq!(updated.title, "Updated Title");
    assert_eq!(updated.author, "Updated Author");
    assert_eq!(updated.year, 2025);
    assert_eq!(updated.isbn, Some("978-1-71-851055-4".to_string()));
}

#[tokio::test]
async fn test_update_book_partial() {
    let (app, _pool) = setup().await;

    let book = create_book(&app, "Original Title", "Original Author").await;

    let body = json!({
        "title": "Only Title Changed"
    });

    let request = Request::builder()
        .method("PUT")
        .uri(&format!("/books/{}", book.id))
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let updated: Book = serde_json::from_value(body).expect("Failed to parse book");
    assert_eq!(updated.title, "Only Title Changed");
    assert_eq!(updated.author, "Original Author");
}

#[tokio::test]
async fn test_update_book_not_found() {
    let (app, _pool) = setup().await;

    let body = json!({
        "title": "New Title",
        "author": "New Author"
    });

    let request = Request::builder()
        .method("PUT")
        .uri("/books/9999")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();

    let (status, _body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_book() {
    let (app, _pool) = setup().await;

    let book = create_book(&app, "Delete Me", "Author").await;

    let request = Request::builder()
        .method("DELETE")
        .uri(&format!("/books/{}", book.id))
        .body(Body::empty())
        .unwrap();

    let (status, _body) = make_request(app.clone(), request).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Verify it's gone
    let request = Request::builder()
        .method("GET")
        .uri(&format!("/books/{}", book.id))
        .body(Body::empty())
        .unwrap();

    let (status, _body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_book_not_found() {
    let (app, _pool) = setup().await;

    let request = Request::builder()
        .method("DELETE")
        .uri("/books/9999")
        .body(Body::empty())
        .unwrap();

    let (status, _body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_empty_list_initially() {
    let (app, _pool) = setup().await;

    let request = Request::builder()
        .method("GET")
        .uri("/books")
        .body(Body::empty())
        .unwrap();

    let (status, body) = make_request(app, request).await;
    assert_eq!(status, StatusCode::OK);
    let books: Vec<Book> = serde_json::from_value(body).expect("Failed to parse books");
    assert!(books.is_empty());
}
