use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use book_api::{app, Db};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn new_app() -> Router {
    app(Db::in_memory().unwrap())
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
    (status, json)
}

#[tokio::test]
async fn health_check() {
    let app = new_app();
    let (s, b) = send(&app, "GET", "/health", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["status"], "ok");
}

#[tokio::test]
async fn create_and_get_book() {
    let app = new_app();
    let (s, b) = send(
        &app,
        "POST",
        "/books",
        Some(json!({"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"})),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let id = b["id"].as_i64().unwrap();
    assert_eq!(b["title"], "Dune");

    let (s, b) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["author"], "Frank Herbert");
    assert_eq!(b["year"], 1965);
    assert_eq!(b["isbn"], "9780441013593");
}

#[tokio::test]
async fn create_requires_title_and_author() {
    let app = new_app();
    let (s, b) = send(&app, "POST", "/books", Some(json!({"year": 2000}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let details: Vec<String> = serde_json::from_value(b["details"].clone()).unwrap();
    assert!(details.contains(&"title is required".to_string()));
    assert!(details.contains(&"author is required".to_string()));

    let (s, _) = send(&app, "POST", "/books", Some(json!({"title": "", "author": "X"}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn malformed_json_is_bad_request() {
    let app = new_app();
    let req = Request::builder()
        .method("POST")
        .uri("/books")
        .header("content-type", "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn list_with_author_filter() {
    let app = new_app();
    for (t, a) in [("Dune", "Frank Herbert"), ("Emma", "Jane Austen"), ("Persuasion", "Jane Austen")] {
        send(&app, "POST", "/books", Some(json!({"title": t, "author": a}))).await;
    }
    let (s, b) = send(&app, "GET", "/books", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b.as_array().unwrap().len(), 3);

    let (s, b) = send(&app, "GET", "/books?author=Jane%20Austen", None).await;
    assert_eq!(s, StatusCode::OK);
    let arr = b.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert!(arr.iter().all(|x| x["author"] == "Jane Austen"));

    let (_, b) = send(&app, "GET", "/books?author=Nobody", None).await;
    assert!(b.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn update_book() {
    let app = new_app();
    let (_, b) = send(&app, "POST", "/books", Some(json!({"title": "Old", "author": "A"}))).await;
    let id = b["id"].as_i64().unwrap();

    let (s, b) = send(
        &app,
        "PUT",
        &format!("/books/{id}"),
        Some(json!({"title": "New", "author": "B", "year": 2020})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["title"], "New");
    assert_eq!(b["year"], 2020);

    let (_, b) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(b["author"], "B");

    let (s, _) = send(&app, "PUT", &format!("/books/{id}"), Some(json!({"title": "No author"}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    let (s, _) = send(&app, "PUT", "/books/9999", Some(json!({"title": "T", "author": "A"}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_book() {
    let app = new_app();
    let (_, b) = send(&app, "POST", "/books", Some(json!({"title": "T", "author": "A"}))).await;
    let id = b["id"].as_i64().unwrap();

    let (s, _) = send(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = send(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_id_and_unknown_route() {
    let app = new_app();
    let (s, b) = send(&app, "GET", "/books/abc", None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(b["error"].is_string());
    let (s, _) = send(&app, "GET", "/nope", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}
