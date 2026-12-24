//! End-to-end API tests. Most drive the router in-process (no sockets) against a
//! fresh in-memory SQLite database; one starts a real TCP server.

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use books_api::{Db, MAX_BODY_BYTES, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

/// A fresh app with its own empty in-memory database.
fn test_app() -> Router {
    app(Db::open_in_memory().expect("in-memory db"))
}

/// Send one request; returns status, headers and the body parsed as JSON
/// (`Value::Null` when the body is empty).
async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(b) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .expect("router is infallible");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body must be valid JSON")
    };
    (status, headers, json)
}

async fn create(app: &Router, title: &str, author: &str) -> Value {
    let body = json!({ "title": title, "author": author, "year": 2000, "isbn": "111" }).to_string();
    let (status, _, book) = send(app, "POST", "/books", Some(&body)).await;
    assert_eq!(status, StatusCode::CREATED, "create failed: {book}");
    book
}

#[tokio::test]
async fn health_check_reports_ok() {
    let app = test_app();
    let (status, _, body) = send(&app, "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn create_book_returns_201_with_location_and_persisted_fields() {
    let app = test_app();
    let payload = r#"{"title":"Nineteen Eighty-Four","author":"George Orwell","year":1949,"isbn":"978-0451524935"}"#;
    let (status, headers, book) = send(&app, "POST", "/books", Some(payload)).await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        book,
        json!({
            "id": 1,
            "title": "Nineteen Eighty-Four",
            "author": "George Orwell",
            "year": 1949,
            "isbn": "978-0451524935"
        })
    );
    assert_eq!(headers[header::LOCATION], "/books/1");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");

    // What was returned is what is stored.
    let (status, _, fetched) = send(&app, "GET", "/books/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, book);
}

#[tokio::test]
async fn year_and_isbn_are_optional_and_come_back_null() {
    let app = test_app();
    let (status, _, book) = send(
        &app,
        "POST",
        "/books",
        Some(r#"{"title":"Dune","author":"Frank Herbert"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(book["year"], Value::Null);
    assert_eq!(book["isbn"], Value::Null);
}

#[tokio::test]
async fn create_rejects_invalid_input_and_stores_nothing() {
    let app = test_app();
    let cases = [
        (r#"{"author":"A"}"#, "title is required"),
        (r#"{"title":"T"}"#, "author is required"),
        (r#"{"title":"","author":"A"}"#, "title must not be empty"),
        (
            r#"{"title":"T","author":"   "}"#,
            "author must not be empty",
        ),
        (r#"{"title":123,"author":"A"}"#, "title must be a string"),
        (
            r#"{"title":"T","author":"A","year":"1999"}"#,
            "year must be an integer",
        ),
        (
            r#"{"title":"T","author":"A","year":-5}"#,
            "year must be between",
        ),
        (
            r#"{"title":"T","author":"A","isbn":42}"#,
            "isbn must be a string",
        ),
    ];
    for (payload, expected) in cases {
        let (status, _, body) = send(&app, "POST", "/books", Some(payload)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "payload: {payload}");
        let details = body["details"].to_string();
        assert!(
            details.contains(expected),
            "payload {payload}: expected {expected:?} in {details}"
        );
        assert_eq!(body["error"], "validation failed");
    }

    // Both required fields missing -> both reported at once.
    let (status, _, body) = send(&app, "POST", "/books", Some("{}")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["details"],
        json!(["title is required", "author is required"])
    );

    // Malformed / non-object bodies are plain bad requests.
    for payload in ["{oops", "", "[]", "\"text\"", "null"] {
        let (status, _, body) = send(&app, "POST", "/books", Some(payload)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "payload: {payload:?}");
        assert!(body["error"].is_string());
    }

    let (_, _, all) = send(&app, "GET", "/books", None).await;
    assert_eq!(all, json!([]), "rejected requests must not create rows");
}

#[tokio::test]
async fn oversized_body_is_rejected_with_413() {
    let app = test_app();
    let huge = format!(
        r#"{{"title":"{}","author":"A"}}"#,
        "x".repeat(MAX_BODY_BYTES)
    );
    let (status, _, body) = send(&app, "POST", "/books", Some(&huge)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn get_unknown_book_is_404_and_bad_id_is_400() {
    let app = test_app();
    let (status, _, body) = send(&app, "GET", "/books/999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "book 999 not found" }));

    for id in ["abc", "0", "-3", "1.5", "99999999999999999999"] {
        let (status, _, body) = send(&app, "GET", &format!("/books/{id}"), None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "id {id}");
        assert!(body["error"].is_string());
    }
}

#[tokio::test]
async fn list_returns_all_books_in_id_order() {
    let app = test_app();
    let (status, _, empty) = send(&app, "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty, json!([]));

    create(&app, "First", "Alice").await;
    create(&app, "Second", "Bob").await;
    create(&app, "Third", "Alice").await;

    let (status, _, all) = send(&app, "GET", "/books", None).await;
    assert_eq!(status, StatusCode::OK);
    let titles: Vec<_> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["First", "Second", "Third"]);
}

#[tokio::test]
async fn list_filters_by_author() {
    let app = test_app();
    create(&app, "Emma", "Jane Austen").await;
    create(&app, "Dracula", "Bram Stoker").await;
    create(&app, "Persuasion", "Jane Austen").await;

    let (status, _, books) = send(&app, "GET", "/books?author=Jane%20Austen", None).await;
    assert_eq!(status, StatusCode::OK);
    let titles: Vec<_> = books
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Emma", "Persuasion"]);

    // Matching is case-insensitive, and '+' decodes to a space.
    let (_, _, books) = send(&app, "GET", "/books?author=bram+stoker", None).await;
    assert_eq!(books.as_array().unwrap().len(), 1);
    assert_eq!(books[0]["title"], "Dracula");

    // Unknown author -> empty list (not an error).
    let (status, _, books) = send(&app, "GET", "/books?author=Nobody", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(books, json!([]));

    // A blank filter is ignored.
    let (_, _, books) = send(&app, "GET", "/books?author=", None).await;
    assert_eq!(books.as_array().unwrap().len(), 3);

    // The value is bound as a parameter, never spliced into SQL.
    let (status, _, books) =
        send(&app, "GET", "/books?author=%27%20OR%20%271%27%3D%271", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(books, json!([]));
}

#[tokio::test]
async fn update_replaces_the_book() {
    let app = test_app();
    let original = create(&app, "Old Title", "Old Author").await;
    let id = original["id"].as_i64().unwrap();

    let payload = r#"{"title":"New Title","author":"New Author","year":2024,"isbn":"999"}"#;
    let (status, _, updated) = send(&app, "PUT", &format!("/books/{id}"), Some(payload)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        updated,
        json!({ "id": id, "title": "New Title", "author": "New Author", "year": 2024, "isbn": "999" })
    );

    let (_, _, fetched) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(fetched, updated);

    // PUT is a full replacement: omitted optional fields are cleared.
    let (status, _, replaced) = send(
        &app,
        "PUT",
        &format!("/books/{id}"),
        Some(r#"{"title":"T2","author":"A2"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        replaced,
        json!({ "id": id, "title": "T2", "author": "A2", "year": null, "isbn": null })
    );

    // The old author no longer matches the filter; the new one does.
    let (_, _, by_old) = send(&app, "GET", "/books?author=Old%20Author", None).await;
    assert_eq!(by_old, json!([]));
    let (_, _, by_new) = send(&app, "GET", "/books?author=A2", None).await;
    assert_eq!(by_new.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn update_validates_input_and_missing_books() {
    let app = test_app();
    let book = create(&app, "Keep", "Me").await;
    let id = book["id"].as_i64().unwrap();

    // Invalid payload -> 400, and the stored book is untouched.
    let (status, _, body) = send(
        &app,
        "PUT",
        &format!("/books/{id}"),
        Some(r#"{"title":"","author":"X"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "validation failed");
    let (status, _, _) = send(&app, "PUT", &format!("/books/{id}"), Some("not json")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, _, fetched) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(fetched, book);

    // Unknown id -> 404; malformed id -> 400.
    let (status, _, _) = send(
        &app,
        "PUT",
        "/books/12345",
        Some(r#"{"title":"T","author":"A"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = send(
        &app,
        "PUT",
        "/books/abc",
        Some(r#"{"title":"T","author":"A"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn delete_removes_the_book_and_ids_are_not_reused() {
    let app = test_app();
    let first = create(&app, "Doomed", "Someone").await;
    let id = first["id"].as_i64().unwrap();

    let (status, _, body) = send(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    let (status, _, _) = send(&app, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = send(&app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "second delete");
    let (status, _, _) = send(&app, "DELETE", "/books/xyz", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (_, _, all) = send(&app, "GET", "/books", None).await;
    assert_eq!(all, json!([]));

    let next = create(&app, "Next", "Someone").await;
    assert!(
        next["id"].as_i64().unwrap() > id,
        "AUTOINCREMENT must not recycle ids"
    );
}

#[tokio::test]
async fn unknown_routes_and_methods_get_json_errors() {
    let app = test_app();
    let (status, _, body) = send(&app, "GET", "/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string());

    let (status, _, body) = send(&app, "PATCH", "/books/1", Some("{}")).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(body["error"].is_string());

    let (status, _, _) = send(&app, "POST", "/health", Some("{}")).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn concurrent_creates_all_succeed_with_distinct_ids() {
    let app = test_app();
    let handles: Vec<_> = (0..25)
        .map(|i| {
            let app = app.clone();
            tokio::spawn(async move {
                let body = json!({ "title": format!("Book {i}"), "author": "Many" }).to_string();
                send(&app, "POST", "/books", Some(&body)).await
            })
        })
        .collect();

    let mut ids = Vec::new();
    for handle in handles {
        let (status, _, book) = handle.await.unwrap();
        assert_eq!(status, StatusCode::CREATED);
        ids.push(book["id"].as_i64().unwrap());
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 25);

    let (_, _, all) = send(&app, "GET", "/books?author=Many", None).await;
    assert_eq!(all.as_array().unwrap().len(), 25);
}

#[tokio::test]
async fn data_survives_reopening_the_database_file() {
    let dir =
        std::env::temp_dir().join(format!("books_api_test_{}_{}", std::process::id(), line!()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("books.db");
    let path_str = path.to_str().unwrap();

    {
        let app = app(Db::open(path_str).unwrap());
        create(&app, "Persistent", "Durable Author").await;
    } // all handles dropped: connection closed

    let app = app(Db::open(path_str).unwrap());
    let (status, _, books) = send(&app, "GET", "/books?author=Durable%20Author", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(books[0]["title"], "Persistent");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn real_tcp_server_speaks_http() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, test_app()).await.unwrap();
    });

    async fn raw(addr: std::net::SocketAddr, request: String) -> String {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).await.unwrap();
        out
    }

    let body = r#"{"title":"Over The Wire","author":"Socket"}"#;
    let post = format!(
        "POST /books HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let response = raw(addr, post).await;
    assert!(response.starts_with("HTTP/1.1 201"), "got: {response}");
    assert!(response.contains(r#""title":"Over The Wire""#));

    let get = "GET /books?author=Socket HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        .to_string();
    let response = raw(addr, get).await;
    assert!(response.starts_with("HTTP/1.1 200"), "got: {response}");
    assert!(response.contains(r#""author":"Socket""#));

    server.abort();
}
