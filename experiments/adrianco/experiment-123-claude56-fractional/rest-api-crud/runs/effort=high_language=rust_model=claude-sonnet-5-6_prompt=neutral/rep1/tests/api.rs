use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use book_api::{Db, app};
use serde_json::{Value, json};
use tower::ServiceExt;

fn test_app() -> Router {
    app(Db::in_memory().expect("in-memory database"))
}

/// Sends a request and returns the status, headers, and JSON body
/// (`Value::Null` if the body is empty).
async fn send_raw(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body should be JSON")
    };
    (status, headers, body)
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(json) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string())),
        None => builder.body(Body::empty()),
    }
    .unwrap();
    let (status, _, body) = send_raw(app, request).await;
    (status, body)
}

fn dune() -> Value {
    json!({
        "title": "Dune",
        "author": "Frank Herbert",
        "year": 1965,
        "isbn": "9780441172719"
    })
}

#[tokio::test]
async fn health_check() {
    let (status, body) = send(&test_app(), Method::GET, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn create_get_update_delete() {
    let app = test_app();

    let request = Request::post("/books")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(dune().to_string()))
        .unwrap();
    let (status, headers, created) = send_raw(&app, request).await;
    assert_eq!(status, StatusCode::CREATED);
    let mut expected = dune();
    expected["id"] = json!(1);
    assert_eq!(created, expected);
    assert_eq!(headers[header::LOCATION], "/books/1");

    let (status, fetched) = send(&app, Method::GET, "/books/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, expected);

    // PUT replaces the whole book: omitted optional fields are cleared.
    let replacement = json!({ "title": "Dune Messiah", "author": "Frank Herbert" });
    let (status, updated) = send(&app, Method::PUT, "/books/1", Some(replacement)).await;
    assert_eq!(status, StatusCode::OK);
    let expected = json!({
        "id": 1,
        "title": "Dune Messiah",
        "author": "Frank Herbert",
        "year": null,
        "isbn": null
    });
    assert_eq!(updated, expected);
    let (_, fetched) = send(&app, Method::GET, "/books/1", None).await;
    assert_eq!(fetched, expected);

    let (status, body) = send(&app, Method::DELETE, "/books/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    let (status, _) = send(&app, Method::GET, "/books/1", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_and_filter_by_author() {
    let app = test_app();

    let (status, body) = send(&app, Method::GET, "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));

    for (title, author) in [
        ("Dune", "Frank Herbert"),
        ("Emma", "Jane Austen"),
        ("Persuasion", "Jane Austen"),
    ] {
        let book = json!({ "title": title, "author": author });
        let (status, _) = send(&app, Method::POST, "/books", Some(book)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let titles = |body: &Value| -> Vec<String> {
        body.as_array()
            .unwrap()
            .iter()
            .map(|b| b["title"].as_str().unwrap().to_owned())
            .collect()
    };

    let (_, all) = send(&app, Method::GET, "/books", None).await;
    assert_eq!(titles(&all), ["Dune", "Emma", "Persuasion"]);

    let (status, austen) = send(&app, Method::GET, "/books?author=jane%20austen", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(titles(&austen), ["Emma", "Persuasion"]);

    // The filter is a whole-name match, and is not interpreted as SQL.
    for query in ["author=Jane", "author=%25", "author=%27%20OR%201%3D1--"] {
        let (status, body) = send(&app, Method::GET, &format!("/books?{query}"), None).await;
        assert_eq!(status, StatusCode::OK, "{query}");
        assert_eq!(body, json!([]), "{query}");
    }
}

#[tokio::test]
async fn title_and_author_are_required() {
    let app = test_app();
    send(&app, Method::POST, "/books", Some(dune())).await;

    let cases = [
        (json!({}), "title is required; author is required"),
        (json!({ "author": "A" }), "title is required"),
        (json!({ "title": "T" }), "author is required"),
        (
            json!({ "title": "   ", "author": "A" }),
            "title is required",
        ),
        (
            json!({ "title": "T", "author": null }),
            "author is required",
        ),
    ];
    for (input, message) in cases {
        for (method, uri) in [(Method::POST, "/books"), (Method::PUT, "/books/1")] {
            let (status, body) = send(&app, method, uri, Some(input.clone())).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{input}");
            assert_eq!(body, json!({ "error": message }), "{input}");
        }
    }

    // Nothing was created or modified.
    let (_, books) = send(&app, Method::GET, "/books", None).await;
    assert_eq!(books.as_array().unwrap().len(), 1);
    assert_eq!(books[0]["title"], "Dune");
}

#[tokio::test]
async fn text_fields_are_trimmed() {
    let input = json!({ "title": "  Dune ", "author": " Frank Herbert ", "isbn": "  " });
    let (status, body) = send(&test_app(), Method::POST, "/books", Some(input)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["title"], "Dune");
    assert_eq!(body["author"], "Frank Herbert");
    assert_eq!(body["isbn"], Value::Null);
}

#[tokio::test]
async fn malformed_requests_get_json_errors() {
    let app = test_app();
    let post = |content_type: &str, body: &'static str| {
        Request::post("/books")
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body))
            .unwrap()
    };
    let empty = |method: Method, uri: &str| {
        Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap()
    };

    let cases = [
        (post("application/json", "{not json"), 400),
        (
            post(
                "application/json",
                r#"{"title":"T","author":"A","year":"old"}"#,
            ),
            400,
        ),
        (post("text/plain", "{}"), 415),
        (empty(Method::GET, "/books/abc"), 400),
        (empty(Method::GET, "/nope"), 404),
        (empty(Method::PATCH, "/books/1"), 405),
    ];
    for (request, expected) in cases {
        let description = format!("{} {}", request.method(), request.uri());
        let (status, _, body) = send_raw(&app, request).await;
        assert_eq!(status.as_u16(), expected, "{description}: {body}");
        assert!(body["error"].is_string(), "{description}: {body}");
    }
}

#[tokio::test]
async fn unknown_ids_are_not_found() {
    let app = test_app();
    for (method, body) in [
        (Method::GET, None),
        (Method::PUT, Some(dune())),
        (Method::DELETE, None),
    ] {
        let (status, body) = send(&app, method, "/books/999", body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "book not found" }));
    }
}

#[tokio::test]
async fn books_persist_across_reopen() {
    let path = std::env::temp_dir().join(format!("book-api-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);

    let first = app(Db::open(&path).unwrap());
    let (status, _) = send(&first, Method::POST, "/books", Some(dune())).await;
    assert_eq!(status, StatusCode::CREATED);
    drop(first);

    let second = app(Db::open(&path).unwrap());
    let (status, body) = send(&second, Method::GET, "/books/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["title"], "Dune");

    drop(second);
    std::fs::remove_file(&path).unwrap();
}
