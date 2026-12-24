use axum::{body::Body, http::{Request, StatusCode}, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => { b = b.header("content-type", "application/json"); Body::from(v.to_string()) }
        None => Body::empty(),
    };
    let r = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let s = r.status();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn new_app() -> Router { books_api::app(books_api::open_db(":memory:")) }

#[tokio::test]
async fn health() {
    let (s, v) = call(&new_app(), "GET", "/health", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "ok");
}

#[tokio::test]
async fn crud_flow() {
    let app = new_app();
    let (s, v) = call(&app, "POST", "/books", Some(json!({"title":"Dune","author":"Herbert","year":1965,"isbn":"123"}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = v["id"].as_i64().unwrap();
    let (s, v) = call(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!((s, v["title"].as_str()), (StatusCode::OK, Some("Dune")));
    let (s, v) = call(&app, "PUT", &format!("/books/{id}"), Some(json!({"title":"Dune 2","author":"Herbert"}))).await;
    assert_eq!((s, v["title"].as_str()), (StatusCode::OK, Some("Dune 2")));
    let (s, _) = call(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = call(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn validation() {
    let app = new_app();
    let (s, _) = call(&app, "POST", "/books", Some(json!({"author":"X"}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&app, "POST", "/books", Some(json!({"title":"  ","author":"X"}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&app, "POST", "/books", Some(json!({"title":"T"}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&app, "PUT", "/books/99", Some(json!({"title":"T","author":"A"}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_and_filter() {
    let app = new_app();
    for (t, a) in [("A", "Ann"), ("B", "Bob"), ("C", "Ann")] {
        call(&app, "POST", "/books", Some(json!({"title":t,"author":a}))).await;
    }
    let (_, v) = call(&app, "GET", "/books", None).await;
    assert_eq!(v.as_array().unwrap().len(), 3);
    let (_, v) = call(&app, "GET", "/books?author=Ann", None).await;
    assert_eq!(v.as_array().unwrap().len(), 2);
}
