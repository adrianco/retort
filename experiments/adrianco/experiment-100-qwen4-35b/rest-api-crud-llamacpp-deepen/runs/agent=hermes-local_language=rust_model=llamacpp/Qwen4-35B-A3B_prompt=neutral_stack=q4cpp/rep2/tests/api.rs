//! End-to-end HTTP tests: every request goes through the real axum router
//! (routing, extractors, validation, storage) and is asserted on status
//! code + JSON body. Uses an in-memory SQLite database per test.

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt; // oneshot()

use book_api::handlers::AppState;
use book_api::store;

fn test_app() -> axum::Router {
    let db = store::init(":memory:").expect("in-memory db init");
    book_api::app(AppState { db })
}

/// Send one request through a clone of the router and return
/// (status, parsed JSON body or Null for empty bodies).
async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .expect("router handles request");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("valid JSON body: {e}"))
    };
    (status, value)
}

async fn create(app: &axum::Router, title: &str, author: &str) -> Value {
    let (status, body) = call(
        app,
        "POST",
        "/books",
        Some(json!({ "title": title, "author": author, "year": 2001, "isbn": "111" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create should succeed: {body}");
    body
}

#[tokio::test]
async fn health_check_returns_ok() {
    let app = test_app();
    let (status, body) = call(&app, "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn create_book_returns_201_with_generated_id() {
    let app = test_app();
    let (status, body) = call(
        &app,
        "POST",
        "/books",
        Some(json!({
            "title": "The Left Hand of Darkness",
            "author": "Ursula K. Le Guin",
            "year": 1969,
            "isbn": "978-0441478125"
        })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["title"], "The Left Hand of Darkness");
    assert_eq!(body["author"], "Ursula K. Le Guin");
    assert_eq!(body["year"], 1969);
    assert_eq!(body["isbn"], "978-0441478125");
    assert!(body["id"].as_i64().unwrap() > 0);
}

#[tokio::test]
async fn create_book_without_title_or_author_is_400() {
    let app = test_app();

    let (status, body) = call(&app, "POST", "/books", Some(json!({ "author": "X" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("title"));

    let (status, body) = call(&app, "POST", "/books", Some(json!({ "title": "X" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("author"));

    // Whitespace-only counts as missing.
    let (status, _) = call(
        &app,
        "POST",
        "/books",
        Some(json!({ "title": "   ", "author": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Nothing was stored.
    let (status, body) = call(&app, "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn malformed_json_body_is_400() {
    let app = test_app();
    let builder = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json");
    let response = app
        .clone()
        .oneshot(builder.body(Body::from("{not json")).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn list_books_supports_author_filter() {
    let app = test_app();
    create(&app, "Dune", "Frank Herbert").await;
    create(&app, "Emma", "Jane Austen").await;
    create(&app, "Solaris", "Stanislaw Lem").await;

    // No filter: everything, ordered by id.
    let (status, body) = call(&app, "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 3);

    // Case-insensitive substring filter.
    let (status, body) = call(&app, "GET", "/books?author=herbert", None).await;
    assert_eq!(status, StatusCode::OK);
    let books = body.as_array().unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0]["author"], "Frank Herbert");

    // Filter with no match returns an empty list, not 404.
    let (status, body) = call(&app, "GET", "/books?author=nobody", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn get_book_by_id() {
    let app = test_app();
    let created = create(&app, "Foundation", "Isaac Asimov").await;
    let id = created["id"].as_i64().unwrap();

    let (status, body) = call(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, created);

    let (status, body) = call(&app, "GET", "/books/999999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn update_book_replaces_fields() {
    let app = test_app();
    let created = create(&app, "Old Title", "Old Author").await;
    let id = created["id"].as_i64().unwrap();

    let (status, body) = call(
        &app,
        "PUT",
        &format!("/books/{id}"),
        Some(json!({ "title": "New Title", "author": "New Author", "year": 2020 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], id);
    assert_eq!(body["title"], "New Title");
    assert_eq!(body["author"], "New Author");
    assert_eq!(body["year"], 2020);
    assert!(body["isbn"].is_null()); // omitted fields are cleared by PUT

    // The change is visible via GET.
    let (status, body) = call(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["title"], "New Title");

    // Updating a missing book is 404; invalid payload on update is 400.
    let (status, _) = call(
        &app,
        "PUT",
        "/books/999999",
        Some(json!({ "title": "x", "author": "y" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = call(
        &app,
        "PUT",
        &format!("/books/{id}"),
        Some(json!({ "author": "y" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn delete_book_returns_204_and_is_idempotent_guarded() {
    let app = test_app();
    let created = create(&app, "To Be Deleted", "Someone").await;
    let id = created["id"].as_i64().unwrap();

    let (status, body) = call(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null); // no content

    let (status, _) = call(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = call(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn non_numeric_id_is_400_with_json_error() {
    let app = test_app();
    let (status, body) = call(&app, "GET", "/books/abc", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("integer"));
}
