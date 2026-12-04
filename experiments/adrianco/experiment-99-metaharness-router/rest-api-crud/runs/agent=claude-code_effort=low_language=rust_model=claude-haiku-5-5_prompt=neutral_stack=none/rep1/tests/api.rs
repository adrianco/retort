use axum::{
    body::Body,
    http::{header::CONTENT_TYPE, Method, Request, StatusCode},
    Router,
};
use book_api::{app, db::Store};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn test_app() -> Router {
    app(Store::in_memory().expect("in-memory db"))
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<&str>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(b) => {
            builder = builder.header(CONTENT_TYPE, "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("json body")
    };
    (status, json)
}

async fn create(app: &Router, payload: Value) -> Value {
    let (status, body) = call(app, Method::POST, "/books", Some(&payload.to_string())).await;
    assert_eq!(status, StatusCode::CREATED, "create failed: {body}");
    body
}

#[tokio::test]
async fn create_and_get_book_round_trip() {
    let app = test_app();
    let created = create(
        &app,
        json!({"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0-306-40615-7"}),
    )
    .await;

    assert_eq!(created["title"], "Dune");
    assert_eq!(created["author"], "Frank Herbert");
    assert_eq!(created["year"], 1965);
    assert_eq!(created["isbn"], "9780306406157");
    let id = created["id"].as_i64().expect("id");

    let (status, fetched) = call(&app, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);

    let (status, _) = call(&app, Method::GET, "/books/9999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_rejects_missing_or_blank_required_fields() {
    let app = test_app();
    let (status, body) = call(
        &app,
        Method::POST,
        "/books",
        Some(&json!({"title": "   ", "year": 2000}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], "validation failed");
    let details = body["details"].as_array().expect("details");
    assert!(details.contains(&json!("title is required")));
    assert!(details.contains(&json!("author is required")));

    let (status, _) = call(&app, Method::POST, "/books", Some("{not json")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = call(
        &app,
        Method::POST,
        "/books",
        Some(&json!({"title": "X", "author": "Y", "isbn": "123"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["details"][0].as_str().unwrap().contains("isbn"));
}

#[tokio::test]
async fn list_supports_author_filter() {
    let app = test_app();
    create(&app, json!({"title": "Dune", "author": "Frank Herbert"})).await;
    create(&app, json!({"title": "Emma", "author": "Jane Austen"})).await;
    create(&app, json!({"title": "Children of Dune", "author": "frank herbert"})).await;

    let (status, all) = call(&app, Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all.as_array().unwrap().len(), 3);

    let (status, filtered) = call(&app, Method::GET, "/books?author=Frank%20Herbert", None).await;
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
async fn update_and_delete_book() {
    let app = test_app();
    let created = create(&app, json!({"title": "Old", "author": "A", "year": 1900})).await;
    let id = created["id"].as_i64().unwrap();

    let (status, updated) = call(
        &app,
        Method::PUT,
        &format!("/books/{id}"),
        Some(&json!({"title": "New", "author": "B"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "New");
    assert_eq!(updated["author"], "B");
    assert_eq!(updated["year"], Value::Null);

    let (status, _) = call(
        &app,
        Method::PUT,
        "/books/9999",
        Some(&json!({"title": "X", "author": "Y"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = call(&app, Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(&app, Method::GET, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = call(&app, Method::DELETE, &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn non_integer_id_is_bad_request() {
    let app = test_app();
    let (status, body) = call(&app, Method::GET, "/books/abc", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn health_endpoint_reports_ok() {
    let app = test_app();
    let (status, body) = call(&app, Method::GET, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"status": "ok"}));
}
