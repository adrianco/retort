//! End-to-end tests of the HTTP API. Requests go through the full axum router
//! (routing, extraction, validation, SQLite storage, JSON serialization)
//! without opening a network socket.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use book_api::{Db, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct TestResponse {
    status: StatusCode,
    location: Option<String>,
    content_type: Option<String>,
    body: Value,
}

fn test_app() -> Router {
    app(Db::open_in_memory().expect("open in-memory database"))
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<Value>) -> TestResponse {
    let raw = body.map(|b| b.to_string());
    send_raw(app, method, uri, raw.as_deref()).await
}

async fn send_raw(app: &Router, method: Method, uri: &str, body: Option<&str>) -> TestResponse {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    let request = builder
        .body(Body::from(body.unwrap_or_default().to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();

    let status = response.status();
    let header_str = |name| {
        response
            .headers()
            .get(name)
            .map(|v: &header::HeaderValue| v.to_str().unwrap().to_owned())
    };
    let location = header_str(header::LOCATION);
    let content_type = header_str(header::CONTENT_TYPE);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "response is not JSON ({e}): {}",
                String::from_utf8_lossy(&bytes)
            )
        })
    };
    TestResponse {
        status,
        location,
        content_type,
        body,
    }
}

async fn create(app: &Router, body: Value) -> Value {
    let res = send(app, Method::POST, "/books", Some(body)).await;
    assert_eq!(
        res.status,
        StatusCode::CREATED,
        "create failed: {}",
        res.body
    );
    res.body
}

fn titles(books: &Value) -> Vec<&str> {
    books
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["title"].as_str().unwrap())
        .collect()
}

fn error_fields(body: &Value) -> Vec<&str> {
    body["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["field"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn health_check_reports_ok() {
    let app = test_app();
    let res = send(&app, Method::GET, "/health", None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, json!({ "status": "ok", "database": "ok" }));
}

#[tokio::test]
async fn create_book_returns_201_with_location_and_book() {
    let app = test_app();
    let res = send(
        &app,
        Method::POST,
        "/books",
        Some(json!({
            "title": "The Left Hand of Darkness",
            "author": "Ursula K. Le Guin",
            "year": 1969,
            "isbn": "978-0-441-47812-5"
        })),
    )
    .await;

    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.content_type.as_deref(), Some("application/json"));
    let id = res.body["id"].as_i64().expect("numeric id");
    assert_eq!(res.location, Some(format!("/books/{id}")));
    assert_eq!(res.body["title"], "The Left Hand of Darkness");
    assert_eq!(res.body["author"], "Ursula K. Le Guin");
    assert_eq!(res.body["year"], 1969);
    assert_eq!(res.body["isbn"], "978-0-441-47812-5");
    assert!(res.body["created_at"].is_string());
    assert!(res.body["updated_at"].is_string());
}

#[tokio::test]
async fn create_book_with_only_required_fields_has_null_optionals() {
    let app = test_app();
    let book = create(&app, json!({ "title": "Beowulf", "author": "Unknown" })).await;
    assert_eq!(book["year"], Value::Null);
    assert_eq!(book["isbn"], Value::Null);
}

#[tokio::test]
async fn create_book_requires_title_and_author() {
    let app = test_app();

    let res = send(&app, Method::POST, "/books", Some(json!({ "year": 2000 }))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["error"], "validation failed");
    assert_eq!(error_fields(&res.body), ["title", "author"]);
    assert_eq!(res.body["details"][0]["message"], "title is required");
    assert_eq!(res.body["details"][1]["message"], "author is required");

    let res = send(
        &app,
        Method::POST,
        "/books",
        Some(json!({ "author": "Someone" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_fields(&res.body), ["title"]);

    let res = send(
        &app,
        Method::POST,
        "/books",
        Some(json!({ "title": "Something" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_fields(&res.body), ["author"]);

    let res = send(
        &app,
        Method::POST,
        "/books",
        Some(json!({ "title": "   ", "author": "" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_fields(&res.body), ["title", "author"]);

    // Nothing invalid was stored.
    let list = send(&app, Method::GET, "/books", None).await;
    assert_eq!(list.body, json!([]));
}

#[tokio::test]
async fn create_book_rejects_wrong_types_and_bad_optional_fields() {
    let app = test_app();
    let res = send(
        &app,
        Method::POST,
        "/books",
        Some(json!({ "title": 123, "author": "A", "year": "nineteen", "isbn": "12345" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_fields(&res.body), ["title", "year", "isbn"]);
    assert_eq!(res.body["details"][0]["message"], "title must be a string");
    assert_eq!(res.body["details"][1]["message"], "year must be an integer");
}

#[tokio::test]
async fn malformed_json_is_a_400_with_json_error() {
    let app = test_app();
    for body in ["{\"title\": ", "not json", "[1, 2]", ""] {
        let res = send_raw(&app, Method::POST, "/books", Some(body)).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "body {body:?}");
        assert!(res.body["error"].is_string(), "body {body:?}");
    }
}

#[tokio::test]
async fn get_book_by_id() {
    let app = test_app();
    let created = create(&app, json!({ "title": "Dune", "author": "Frank Herbert" })).await;
    let id = created["id"].as_i64().unwrap();

    let res = send(&app, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, created);
}

#[tokio::test]
async fn get_missing_or_invalid_id() {
    let app = test_app();
    let res = send(&app, Method::GET, "/books/999", None).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body, json!({ "error": "book 999 not found" }));

    let res = send(&app, Method::GET, "/books/abc", None).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert!(
        res.body["error"]
            .as_str()
            .unwrap()
            .contains("invalid book id")
    );
}

#[tokio::test]
async fn list_books_and_filter_by_author() {
    let app = test_app();
    let empty = send(&app, Method::GET, "/books", None).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert_eq!(empty.body, json!([]));

    create(
        &app,
        json!({ "title": "Emma", "author": "Jane Austen", "year": 1815 }),
    )
    .await;
    create(
        &app,
        json!({ "title": "Dune", "author": "Frank Herbert", "year": 1965 }),
    )
    .await;
    create(
        &app,
        json!({ "title": "Persuasion", "author": "Jane Austen", "year": 1817 }),
    )
    .await;

    let all = send(&app, Method::GET, "/books", None).await;
    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(titles(&all.body), ["Emma", "Dune", "Persuasion"]);

    let exact = send(&app, Method::GET, "/books?author=Jane%20Austen", None).await;
    assert_eq!(exact.status, StatusCode::OK);
    assert_eq!(titles(&exact.body), ["Emma", "Persuasion"]);

    let partial = send(&app, Method::GET, "/books?author=austen", None).await;
    assert_eq!(titles(&partial.body), ["Emma", "Persuasion"]);

    let herbert = send(&app, Method::GET, "/books?author=Frank+Herbert", None).await;
    assert_eq!(titles(&herbert.body), ["Dune"]);

    let none = send(&app, Method::GET, "/books?author=Tolkien", None).await;
    assert_eq!(none.status, StatusCode::OK);
    assert_eq!(none.body, json!([]));

    // An empty filter is the same as no filter.
    let blank = send(&app, Method::GET, "/books?author=", None).await;
    assert_eq!(titles(&blank.body).len(), 3);
}

#[tokio::test]
async fn update_book_replaces_all_fields() {
    let app = test_app();
    let created = create(
        &app,
        json!({ "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "0441013597" }),
    )
    .await;
    let uri = format!("/books/{}", created["id"]);

    let res = send(
        &app,
        Method::PUT,
        &uri,
        Some(json!({
            "title": "Dune Messiah",
            "author": "Frank Herbert",
            "year": 1969,
            "isbn": "978-0-593-09823-5"
        })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["id"], created["id"]);
    assert_eq!(res.body["title"], "Dune Messiah");
    assert_eq!(res.body["year"], 1969);
    assert_eq!(res.body["isbn"], "978-0-593-09823-5");
    assert_eq!(res.body["created_at"], created["created_at"]);

    // The change is persisted.
    let fetched = send(&app, Method::GET, &uri, None).await;
    assert_eq!(fetched.body, res.body);
}

#[tokio::test]
async fn update_book_with_partial_body_keeps_other_fields() {
    let app = test_app();
    let created = create(
        &app,
        json!({ "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "0441013597" }),
    )
    .await;
    let uri = format!("/books/{}", created["id"]);

    let res = send(&app, Method::PUT, &uri, Some(json!({ "year": 1966 }))).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["title"], "Dune");
    assert_eq!(res.body["author"], "Frank Herbert");
    assert_eq!(res.body["year"], 1966);
    assert_eq!(res.body["isbn"], "0441013597");

    // Explicit null clears an optional field.
    let res = send(&app, Method::PUT, &uri, Some(json!({ "isbn": null }))).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["isbn"], Value::Null);
    assert_eq!(res.body["year"], 1966);

    // PATCH is accepted as an alias.
    let res = send(
        &app,
        Method::PATCH,
        &uri,
        Some(json!({ "title": "Dune (1965)" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["title"], "Dune (1965)");
}

#[tokio::test]
async fn update_book_validation_and_not_found() {
    let app = test_app();
    let created = create(&app, json!({ "title": "Dune", "author": "Frank Herbert" })).await;
    let uri = format!("/books/{}", created["id"]);

    let res = send(
        &app,
        Method::PUT,
        &uri,
        Some(json!({ "title": "", "author": null })),
    )
    .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(error_fields(&res.body), ["title", "author"]);

    let res = send(&app, Method::PUT, &uri, Some(json!({}))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    let res = send_raw(&app, Method::PUT, &uri, Some("{oops")).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    // Failed updates leave the book untouched.
    let fetched = send(&app, Method::GET, &uri, None).await;
    assert_eq!(fetched.body, created);

    let res = send(
        &app,
        Method::PUT,
        "/books/999",
        Some(json!({ "title": "X", "author": "Y" })),
    )
    .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"], "book 999 not found");
}

#[tokio::test]
async fn delete_book_then_it_is_gone() {
    let app = test_app();
    let keep = create(&app, json!({ "title": "Emma", "author": "Jane Austen" })).await;
    let doomed = create(&app, json!({ "title": "Dune", "author": "Frank Herbert" })).await;
    let uri = format!("/books/{}", doomed["id"]);

    let res = send(&app, Method::DELETE, &uri, None).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(res.body, Value::Null, "204 must have an empty body");

    assert_eq!(
        send(&app, Method::GET, &uri, None).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(&app, Method::DELETE, &uri, None).await.status,
        StatusCode::NOT_FOUND
    );

    let list = send(&app, Method::GET, "/books", None).await;
    assert_eq!(list.body, json!([keep]));
}

#[tokio::test]
async fn unknown_routes_and_methods_return_json_errors() {
    let app = test_app();
    let res = send(&app, Method::GET, "/authors", None).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body, json!({ "error": "resource not found" }));

    let res = send(&app, Method::DELETE, "/books", None).await;
    assert_eq!(res.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(res.body, json!({ "error": "method not allowed" }));
}

#[tokio::test]
async fn data_persists_in_sqlite_file_across_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("books.db");

    let id = {
        let app = app(Db::open(&path).unwrap());
        let book = create(&app, json!({ "title": "Dune", "author": "Frank Herbert" })).await;
        book["id"].as_i64().unwrap()
    };

    // A fresh application instance on the same file sees the stored book.
    let app = app(Db::open(&path).unwrap());
    let res = send(&app, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["title"], "Dune");
}
