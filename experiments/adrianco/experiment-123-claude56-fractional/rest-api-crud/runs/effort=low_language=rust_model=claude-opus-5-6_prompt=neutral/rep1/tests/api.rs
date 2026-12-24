use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use books_api::{app, db::Db};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn test_app() -> Router {
    app(Db::open_in_memory().unwrap())
}

/// Send a request; an empty response body is returned as `Value::Null`.
async fn send(app: &Router, method: &str, uri: &str, body: Option<&str>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if body.is_some() {
        req = req.header(header::CONTENT_TYPE, "application/json");
    }
    let req = req
        .body(Body::from(body.unwrap_or_default().to_owned()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response should be JSON")
    };
    (status, value)
}

async fn add(app: &Router, title: &str, author: &str) -> i64 {
    let body = json!({"title": title, "author": author}).to_string();
    let (status, book) = send(app, "POST", "/books", Some(&body)).await;
    assert_eq!(status, StatusCode::CREATED);
    book["id"].as_i64().unwrap()
}

#[tokio::test]
async fn health_is_ok() {
    let (status, body) = send(&test_app(), "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"status": "ok"}));
}

#[tokio::test]
async fn create_then_get() {
    let app = test_app();
    let input =
        json!({"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"});
    let (status, created) = send(&app, "POST", "/books", Some(&input.to_string())).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        created,
        json!({"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"})
    );

    let (status, fetched) = send(&app, "GET", "/books/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn create_sets_location_header() {
    let req = Request::post("/books")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"title":"T","author":"A"}"#))
        .unwrap();
    let res = test_app().oneshot(req).await.unwrap();
    assert_eq!(res.headers()[header::LOCATION], "/books/1");
}

#[tokio::test]
async fn invalid_bodies_are_rejected_by_create_and_update() {
    let app = test_app();
    let id = add(&app, "Original", "Author").await;
    let uri = format!("/books/{id}");

    for body in [
        r#"{"author": "A"}"#,
        r#"{"title": "T"}"#,
        r#"{"title": "  ", "author": "A"}"#,
        r#"{"title": "T", "author": null}"#,
        r#"{"title": "T", "author": "A", "year": "1999"}"#,
        r#"{"title": 5, "author": "A"}"#,
        "{not json",
    ] {
        for (method, uri) in [("POST", "/books"), ("PUT", uri.as_str())] {
            let (status, res) = send(&app, method, uri, Some(body)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {body}");
            assert!(res["error"].is_string());
        }
    }

    let (_, books) = send(&app, "GET", "/books", None).await;
    assert_eq!(books.as_array().unwrap().len(), 1);
    assert_eq!(books[0]["title"], "Original");
}

#[tokio::test]
async fn list_and_filter_by_author() {
    let app = test_app();
    let (status, books) = send(&app, "GET", "/books", None).await;
    assert_eq!((status, books), (StatusCode::OK, json!([])));

    add(&app, "Dune", "Frank Herbert").await;
    add(&app, "Emma", "Jane Austen").await;
    add(&app, "Persuasion", "Jane Austen").await;

    let count = |v: &Value| v.as_array().unwrap().len();
    let (_, books) = send(&app, "GET", "/books", None).await;
    assert_eq!(count(&books), 3);

    let (_, books) = send(&app, "GET", "/books?author=jane%20austen", None).await;
    assert_eq!(count(&books), 2);
    assert_eq!(books[0]["title"], "Emma");
    assert_eq!(books[1]["title"], "Persuasion");

    // Input is bound as a parameter, not interpolated into SQL.
    let (status, books) = send(&app, "GET", "/books?author='%20OR%201=1--", None).await;
    assert_eq!((status, books), (StatusCode::OK, json!([])));
}

#[tokio::test]
async fn update_replaces_all_fields() {
    let app = test_app();
    let input = r#"{"title":"Old","author":"A","year":1990,"isbn":"123"}"#;
    send(&app, "POST", "/books", Some(input)).await;

    let new = r#"{"title":"New","author":"B","year":2001}"#;
    let (status, updated) = send(&app, "PUT", "/books/1", Some(new)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        updated,
        json!({"id": 1, "title": "New", "author": "B", "year": 2001, "isbn": null})
    );
    let (_, fetched) = send(&app, "GET", "/books/1", None).await;
    assert_eq!(fetched, updated);
}

#[tokio::test]
async fn delete_removes_book() {
    let app = test_app();
    let id = add(&app, "T", "A").await;
    let uri = format!("/books/{id}");
    assert_eq!(
        send(&app, "DELETE", &uri, None).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(send(&app, "GET", &uri, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn errors_are_json_with_matching_status() {
    let app = test_app();
    let body = Some(r#"{"title":"T","author":"A"}"#);
    for (method, uri, body, expected) in [
        ("GET", "/books/99", None, StatusCode::NOT_FOUND),
        ("PUT", "/books/99", body, StatusCode::NOT_FOUND),
        ("DELETE", "/books/99", None, StatusCode::NOT_FOUND),
        ("GET", "/books/abc", None, StatusCode::BAD_REQUEST),
        ("GET", "/nope", None, StatusCode::NOT_FOUND),
        ("PATCH", "/books", None, StatusCode::METHOD_NOT_ALLOWED),
        ("POST", "/books", None, StatusCode::UNSUPPORTED_MEDIA_TYPE),
    ] {
        let (status, res) = send(&app, method, uri, body).await;
        assert_eq!(status, expected, "{method} {uri}");
        assert!(res["error"].is_string(), "{method} {uri}");
    }
}

#[tokio::test]
async fn data_survives_reopening_the_database() {
    let path = std::env::temp_dir().join(format!("books-api-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let app = app(Db::open(&path).unwrap());
        add(&app, "Dune", "Frank Herbert").await;
    }
    let (status, book) = send(&app(Db::open(&path).unwrap()), "GET", "/books/1", None).await;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(book["title"], "Dune");
}
