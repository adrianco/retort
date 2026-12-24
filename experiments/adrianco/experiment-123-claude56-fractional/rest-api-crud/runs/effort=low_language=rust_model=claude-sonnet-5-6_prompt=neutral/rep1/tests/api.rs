use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode},
    Router,
};
use rusqlite::Connection;
use serde_json::{json, Value};
use tower::ServiceExt;

fn app() -> Router {
    books_api::app(Connection::open_in_memory().unwrap()).unwrap()
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if body.is_some() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_owned()));
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body should be JSON")
    };
    (status, value)
}

const DUNE: &str =
    r#"{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}"#;

#[tokio::test]
async fn health_check() {
    let (status, body) = send(&app(), Method::GET, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"status": "ok"}));
}

#[tokio::test]
async fn crud_lifecycle() {
    let app = app();

    let (status, created) = send(&app, Method::POST, "/books", Some(DUNE)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        created,
        json!({"id": 1, "title": "Dune", "author": "Frank Herbert",
               "year": 1965, "isbn": "9780441013593"})
    );

    let (status, fetched) = send(&app, Method::GET, "/books/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);

    let update = r#"{"title":"Dune Messiah","author":"Frank Herbert","year":1969}"#;
    let (status, updated) = send(&app, Method::PUT, "/books/1", Some(update)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Dune Messiah");
    assert_eq!(updated["isbn"], Value::Null);
    assert_eq!(send(&app, Method::GET, "/books/1", None).await.1, updated);

    let (status, body) = send(&app, Method::DELETE, "/books/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    for method in [Method::GET, Method::DELETE] {
        let (status, _) = send(&app, method, "/books/1", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, _) = send(&app, Method::PUT, "/books/1", Some(DUNE)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_and_filter_by_author() {
    let app = app();
    assert_eq!(send(&app, Method::GET, "/books", None).await.1, json!([]));

    send(&app, Method::POST, "/books", Some(DUNE)).await;
    let emma = r#"{"title":"Emma","author":"Jane Austen"}"#;
    send(&app, Method::POST, "/books", Some(emma)).await;

    let (status, all) = send(&app, Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all.as_array().unwrap().len(), 2);

    let (_, filtered) = send(&app, Method::GET, "/books?author=jane%20austen", None).await;
    assert_eq!(filtered.as_array().unwrap().len(), 1);
    assert_eq!(filtered[0]["title"], "Emma");

    let (_, none) = send(&app, Method::GET, "/books?author=Nobody", None).await;
    assert_eq!(none, json!([]));
}

#[tokio::test]
async fn rejects_invalid_input() {
    let app = app();
    send(&app, Method::POST, "/books", Some(DUNE)).await;

    let cases = [
        (r#"{}"#, StatusCode::BAD_REQUEST),
        (r#"{"title":"T"}"#, StatusCode::BAD_REQUEST),
        (r#"{"author":"A"}"#, StatusCode::BAD_REQUEST),
        (r#"{"title":"  ","author":"A"}"#, StatusCode::BAD_REQUEST),
        (r#"{"title":"T","author":null}"#, StatusCode::BAD_REQUEST),
        (r#"{not json"#, StatusCode::BAD_REQUEST),
        (
            r#"{"title":"T","author":"A","year":"x"}"#,
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ];
    for (input, expected) in cases {
        for (method, uri) in [(Method::POST, "/books"), (Method::PUT, "/books/1")] {
            let (status, body) = send(&app, method, uri, Some(input)).await;
            assert_eq!(status, expected, "{uri} {input}");
            assert!(body["error"].is_string(), "{body}");
        }
    }

    // Nothing was created or modified.
    let (_, all) = send(&app, Method::GET, "/books", None).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    assert_eq!(all[0]["title"], "Dune");
}

#[tokio::test]
async fn routing_errors_are_json() {
    let app = app();
    for (method, uri, expected) in [
        (Method::GET, "/books/abc", StatusCode::BAD_REQUEST),
        (Method::GET, "/nope", StatusCode::NOT_FOUND),
        (Method::PATCH, "/books", StatusCode::METHOD_NOT_ALLOWED),
    ] {
        let (status, body) = send(&app, method, uri, None).await;
        assert_eq!(status, expected, "{uri}");
        assert!(body["error"].is_string());
    }
}
