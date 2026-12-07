//! End-to-end tests exercising the HTTP API against an in-memory database.

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use books_api::{app, db::Store};
use serde_json::{json, Value};
use tower::ServiceExt;

fn router() -> Router {
    app(Store::in_memory().expect("in-memory db"))
}

async fn send(router: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            builder = builder.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response is JSON")
    };
    (status, value)
}

#[tokio::test]
async fn health_endpoint_reports_ok() {
    let (status, body) = send(&router(), "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn full_crud_lifecycle() {
    let api = router();

    let (status, created) = send(
        &api,
        "POST",
        "/books",
        Some(json!({ "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0-441-17271-9" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["title"], "Dune");
    assert_eq!(created["isbn"], "9780441172719");

    let (status, fetched) = send(&api, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);

    let (status, updated) = send(
        &api,
        "PUT",
        &format!("/books/{id}"),
        Some(json!({ "title": "Dune Messiah", "author": "Frank Herbert" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Dune Messiah");
    assert_eq!(updated["year"], Value::Null);

    let (status, _) = send(&api, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, body) = send(&api, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "book not found");
}

#[tokio::test]
async fn list_supports_author_filter() {
    let api = router();
    for (title, author) in [("Dune", "Frank Herbert"), ("Emma", "Jane Austen"), ("Children of Dune", "Frank Herbert")] {
        let (status, _) = send(&api, "POST", "/books", Some(json!({ "title": title, "author": author }))).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, all) = send(&api, "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all.as_array().unwrap().len(), 3);

    let (status, filtered) = send(&api, "GET", "/books?author=Frank%20Herbert", None).await;
    assert_eq!(status, StatusCode::OK);
    let titles: Vec<&str> = filtered
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Dune", "Children of Dune"]);
}

#[tokio::test]
async fn create_rejects_missing_required_fields() {
    let api = router();
    let (status, body) = send(&api, "POST", "/books", Some(json!({ "year": 2000 }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "validation failed");
    let details = body["details"].as_array().unwrap();
    assert!(details.iter().any(|d| d == "title is required"));
    assert!(details.iter().any(|d| d == "author is required"));

    let (status, _) = send(&api, "POST", "/books", Some(json!({ "title": "  ", "author": "x" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn malformed_json_and_bad_isbn_are_rejected() {
    let api = router();

    let request = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let response = api.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let (status, body) = send(
        &api,
        "POST",
        "/books",
        Some(json!({ "title": "T", "author": "A", "isbn": "123" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["details"][0].as_str().unwrap().contains("isbn"));
}

#[tokio::test]
async fn duplicate_isbn_returns_conflict() {
    let api = router();
    let payload = json!({ "title": "T", "author": "A", "isbn": "0306406152" });
    assert_eq!(send(&api, "POST", "/books", Some(payload.clone())).await.0, StatusCode::CREATED);
    assert_eq!(send(&api, "POST", "/books", Some(payload)).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn update_and_delete_unknown_id_return_not_found() {
    let api = router();
    let (status, _) = send(&api, "PUT", "/books/999", Some(json!({ "title": "T", "author": "A" }))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&api, "DELETE", "/books/999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_validates_input() {
    let api = router();
    let (_, created) = send(&api, "POST", "/books", Some(json!({ "title": "T", "author": "A" }))).await;
    let id = created["id"].as_i64().unwrap();
    let (status, _) = send(&api, "PUT", &format!("/books/{id}"), Some(json!({ "title": "" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
