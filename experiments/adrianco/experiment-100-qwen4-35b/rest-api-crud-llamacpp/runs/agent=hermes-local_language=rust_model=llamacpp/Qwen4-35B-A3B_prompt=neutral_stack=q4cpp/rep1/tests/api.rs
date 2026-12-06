//! Integration tests exercising the full HTTP stack in-process.
//!
//! Each test builds a fresh router backed by an isolated in-memory SQLite
//! database and drives it with `tower::ServiceExt::oneshot`, so no network
//! port is bound and tests run in parallel without interference.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use book_api::{app, create_repo};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

/// Build a fresh router backed by an isolated in-memory database.
fn test_app() -> Router {
    let repo = create_repo(":memory:").expect("failed to open in-memory db");
    app(Arc::new(repo))
}

/// Send a request to the router and return `(status, parsed JSON body)`.
///
/// An empty response body is represented as `Value::Null`.
async fn send(
    router: Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(value) => builder
            .header("content-type", "application/json")
            .body(Body::from(value.to_string()))
            .expect("build request"),
        None => builder.body(Body::empty()).expect("build request"),
    };

    let response = router.oneshot(request).await.expect("call router");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("read body")
        .to_bytes();

    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("valid JSON body")
    };
    (status, parsed)
}

#[tokio::test]
async fn health_returns_ok() {
    let app = test_app();
    let (status, body) = send(app, Method::GET, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn create_then_get_book() {
    let app = test_app();
    let payload = json!({
        "title": "Dune",
        "author": "Frank Herbert",
        "year": 1965,
        "isbn": "978-0441013593"
    });

    let (status, created) = send(app.clone(), Method::POST, "/books", Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["title"], json!("Dune"));
    assert_eq!(created["author"], json!("Frank Herbert"));
    let id = created["id"].as_i64().expect("id present");
    assert!(id > 0);

    let (status, fetched) = send(app, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["title"], json!("Dune"));
    assert_eq!(fetched["year"], json!(1965));
    assert_eq!(fetched["isbn"], json!("978-0441013593"));
}

#[tokio::test]
async fn create_requires_title_and_author() {
    let app = test_app();

    // Missing title.
    let (status, body) = send(
        app.clone(),
        Method::POST,
        "/books",
        Some(json!({ "author": "Some Author" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("title"));

    // Missing author.
    let (status, body) = send(
        app.clone(),
        Method::POST,
        "/books",
        Some(json!({ "title": "Some Title" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("author"));

    // Whitespace-only title is still invalid.
    let (status, _body) = send(
        app.clone(),
        Method::POST,
        "/books",
        Some(json!({ "title": "   ", "author": "Someone" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Nothing was persisted by the rejected requests.
    let (status, list) = send(app, Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn list_and_filter_by_author() {
    let app = test_app();
    let seed = [
        json!({ "title": "Dune", "author": "Frank Herbert" }),
        json!({ "title": "Dune Messiah", "author": "Frank Herbert" }),
        json!({ "title": "Neuromancer", "author": "William Gibson" }),
    ];
    for book in seed {
        let (status, _) = send(app.clone(), Method::POST, "/books", Some(book)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    // No filter -> all three books.
    let (status, all) = send(app.clone(), Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all.as_array().unwrap().len(), 3);

    // Case-insensitive author substring filter.
    let (status, filtered) = send(app.clone(), Method::GET, "/books?author=herbert", None).await;
    assert_eq!(status, StatusCode::OK);
    let arr = filtered.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert!(arr.iter().all(|b| b["author"] == json!("Frank Herbert")));

    let (status, gibson) = send(app, Method::GET, "/books?author=gibson", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(gibson.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn update_book() {
    let app = test_app();
    let (status, created) = send(
        app.clone(),
        Method::POST,
        "/books",
        Some(json!({ "title": "Old Title", "author": "Old Author" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();

    let (status, updated) = send(
        app.clone(),
        Method::PUT,
        &format!("/books/{id}"),
        Some(json!({
            "title": "New Title",
            "author": "New Author",
            "year": 2020
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], json!("New Title"));
    assert_eq!(updated["author"], json!("New Author"));
    assert_eq!(updated["year"], json!(2020));

    // Updating a nonexistent book -> 404.
    let (status, _body) = send(
        app,
        Method::PUT,
        "/books/999999",
        Some(json!({ "title": "X", "author": "Y" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_book() {
    let app = test_app();
    let (status, created) = send(
        app.clone(),
        Method::POST,
        "/books",
        Some(json!({ "title": "Temp", "author": "Nobody" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();

    let (status, _body) = send(app.clone(), Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Gone afterwards.
    let (status, _body) = send(app.clone(), Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Deleting again -> 404.
    let (status, _body) = send(app, Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_missing_book_returns_404() {
    let app = test_app();
    let (status, body) = send(app, Method::GET, "/books/12345", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());
}
