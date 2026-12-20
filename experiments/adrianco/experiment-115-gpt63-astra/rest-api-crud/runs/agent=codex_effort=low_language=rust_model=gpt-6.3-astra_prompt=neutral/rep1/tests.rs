use super::*;
use axum::{
    body::{to_bytes, Body},
    http::Request,
};
use serde_json::Value;
use tower::ServiceExt;

fn service() -> Router {
    app(Connection::open_in_memory().unwrap()).unwrap()
}

async fn call(router: &Router, method: &str, path: &str, data: Value, status: u16) -> Value {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(if data.is_null() {
            Body::empty()
        } else {
            Body::from(data.to_string())
        })
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()["content-type"], "application/json");
    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
}

#[tokio::test]
async fn health() {
    assert_eq!(
        call(&service(), "GET", "/health", Value::Null, 200).await,
        json!({"status":"ok"})
    );
}

#[tokio::test]
async fn lifecycle() {
    let api = service();
    let book = call(
        &api,
        "POST",
        "/books",
        json!({"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0123"}),
        201,
    )
    .await;
    assert_eq!(
        book,
        json!({"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0123"})
    );
    assert_eq!(call(&api, "GET", "/books/1", Value::Null, 200).await, book);
    let updated = call(
        &api,
        "PUT",
        "/books/1",
        json!({"title":"Dune Messiah","author":"Frank Herbert"}),
        200,
    )
    .await;
    assert_eq!(
        updated,
        json!({"id":1,"title":"Dune Messiah","author":"Frank Herbert","year":null,"isbn":null})
    );
    assert_eq!(
        call(&api, "GET", "/books/1", Value::Null, 200).await,
        updated
    );
    call(&api, "DELETE", "/books/1", Value::Null, 200).await;
    for method in ["GET", "DELETE", "PUT"] {
        call(&api, method, "/books/1", book.clone(), 404).await;
    }
}

#[tokio::test]
async fn filter_by_author() {
    let api = service();
    let a = call(
        &api,
        "POST",
        "/books",
        json!({"title":"A","author":"One Two"}),
        201,
    )
    .await;
    let b = call(
        &api,
        "POST",
        "/books",
        json!({"title":"B","author":"Other"}),
        201,
    )
    .await;
    assert_eq!(
        call(&api, "GET", "/books", Value::Null, 200).await,
        json!([a, b])
    );
    assert_eq!(
        call(&api, "GET", "/books?author=One%20Two", Value::Null, 200).await,
        json!([a])
    );
}

#[tokio::test]
async fn required_fields() {
    let api = service();
    for bad in [
        json!({"title":"A"}),
        json!({"author":"B"}),
        json!({"title":" ","author":"B"}),
        json!({"title":"A","author":""}),
    ] {
        assert!(call(&api, "POST", "/books", bad.clone(), 422).await["error"].is_string());
        call(&api, "PUT", "/books/1", bad, 422).await;
    }
    assert_eq!(
        call(&api, "GET", "/books", Value::Null, 200).await,
        json!([])
    );
}
