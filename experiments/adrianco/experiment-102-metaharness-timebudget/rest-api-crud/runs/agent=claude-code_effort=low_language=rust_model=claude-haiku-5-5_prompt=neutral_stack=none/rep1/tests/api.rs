use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use book_api::{app, db::Store};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn new_app() -> Router {
    app(Store::open_in_memory().expect("in-memory db"))
}

/// Sends one request and returns the status, the parsed JSON body (Null if empty),
/// and the Location header if present.
async fn send(
    router: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value, Option<String>) {
    let (payload, content_type) = match body {
        Some(v) => (Body::from(v.to_string()), Some("application/json")),
        None => (Body::empty(), None),
    };
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(ct) = content_type {
        builder = builder.header("content-type", ct);
    }
    let response = router
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();

    let status = response.status();
    let location = response
        .headers()
        .get("location")
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response is JSON")
    };
    (status, json, location)
}

fn dune() -> Value {
    json!({
        "title": "Dune",
        "author": "Frank Herbert",
        "year": 1965,
        "isbn": "978-0-306-40615-7"
    })
}

#[tokio::test]
async fn health_reports_ok() {
    let router = new_app();
    let (status, body, _) = send(&router, Method::GET, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn create_then_get_roundtrip() {
    let router = new_app();

    let (status, created, location) = send(&router, Method::POST, "/books", Some(dune())).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    assert_eq!(location, Some(format!("/books/{id}")));
    assert_eq!(created["title"], "Dune");
    assert_eq!(created["isbn"], "9780306406157", "isbn is normalized");

    let (status, fetched, _) = send(&router, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn optional_fields_may_be_omitted() {
    let router = new_app();
    let (status, body, _) = send(
        &router,
        Method::POST,
        "/books",
        Some(json!({ "title": "Untitled Notes", "author": "Anon" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["year"], Value::Null);
    assert_eq!(body["isbn"], Value::Null);
}

#[tokio::test]
async fn create_rejects_missing_title_and_author() {
    let router = new_app();
    let (status, body, _) = send(&router, Method::POST, "/books", Some(json!({ "year": 2000 }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "validation failed");
    let details = body["details"].as_array().unwrap();
    assert!(details.contains(&json!("title is required")));
    assert!(details.contains(&json!("author is required")));

    // Nothing was stored.
    let (_, list, _) = send(&router, Method::GET, "/books", None).await;
    assert_eq!(list, json!([]));
}

#[tokio::test]
async fn create_rejects_malformed_json() {
    let router = new_app();
    let request = Request::builder()
        .method(Method::POST)
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn duplicate_isbn_is_conflict() {
    let router = new_app();
    let (status, _, _) = send(&router, Method::POST, "/books", Some(dune())).await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, body, _) = send(&router, Method::POST, "/books", Some(dune())).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body["error"].as_str().unwrap().contains("isbn"));
}

#[tokio::test]
async fn list_filters_by_author_case_insensitively() {
    let router = new_app();
    send(&router, Method::POST, "/books", Some(dune())).await;
    send(
        &router,
        Method::POST,
        "/books",
        Some(json!({ "title": "Emma", "author": "Jane Austen" })),
    )
    .await;
    send(
        &router,
        Method::POST,
        "/books",
        Some(json!({ "title": "Persuasion", "author": "jane austen" })),
    )
    .await;

    let (status, all, _) = send(&router, Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all.as_array().unwrap().len(), 3);

    let (status, austen, _) =
        send(&router, Method::GET, "/books?author=JANE%20AUSTEN", None).await;
    assert_eq!(status, StatusCode::OK);
    let titles: Vec<&str> = austen
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Emma", "Persuasion"]);
}

#[tokio::test]
async fn get_unknown_id_is_not_found() {
    let router = new_app();
    let (status, body, _) = send(&router, Method::GET, "/books/999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "book not found");
}

#[tokio::test]
async fn non_numeric_id_is_bad_request() {
    let router = new_app();
    let (status, _, _) = send(&router, Method::GET, "/books/abc", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_replaces_fields() {
    let router = new_app();
    let (_, created, _) = send(&router, Method::POST, "/books", Some(dune())).await;
    let id = created["id"].as_i64().unwrap();

    let (status, updated, _) = send(
        &router,
        Method::PUT,
        &format!("/books/{id}"),
        Some(json!({ "title": "Dune Messiah", "author": "Frank Herbert", "year": 1969 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["id"], id);
    assert_eq!(updated["title"], "Dune Messiah");
    assert_eq!(updated["year"], 1969);
    assert_eq!(updated["isbn"], Value::Null);
}

#[tokio::test]
async fn update_validates_and_handles_missing_book() {
    let router = new_app();
    let (_, created, _) = send(&router, Method::POST, "/books", Some(dune())).await;
    let id = created["id"].as_i64().unwrap();

    let (status, _, _) = send(
        &router,
        Method::PUT,
        &format!("/books/{id}"),
        Some(json!({ "title": "", "author": "X" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = send(
        &router,
        Method::PUT,
        "/books/999",
        Some(json!({ "title": "T", "author": "A" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_removes_book() {
    let router = new_app();
    let (_, created, _) = send(&router, Method::POST, "/books", Some(dune())).await;
    let id = created["id"].as_i64().unwrap();

    let (status, _, _) = send(&router, Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = send(&router, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = send(&router, Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
