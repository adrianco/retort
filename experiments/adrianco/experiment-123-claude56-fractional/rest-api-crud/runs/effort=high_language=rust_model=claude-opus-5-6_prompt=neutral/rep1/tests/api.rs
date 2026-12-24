use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use books_api::{Store, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn app() -> Router {
    router(Store::in_memory().unwrap())
}

async fn send_raw(app: &Router, method: &str, uri: &str, body: Option<&str>) -> Response {
    let mut request = Request::builder().method(method).uri(uri);
    if body.is_some() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_owned()));
    app.clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap()
}

/// Reads a response, requiring any non-empty body to be JSON.
async fn read(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body should be JSON")
    };
    (status, body)
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let body = body.map(|b| b.to_string());
    read(send_raw(app, method, uri, body.as_deref()).await).await
}

fn dune() -> Value {
    json!({"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"})
}

async fn create(app: &Router, body: Value) -> i64 {
    let (status, book) = send(app, "POST", "/books", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    book["id"].as_i64().unwrap()
}

#[tokio::test]
async fn health_reports_ok() {
    let (status, body) = send(&app(), "GET", "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"status": "ok"}));
}

#[tokio::test]
async fn created_book_can_be_fetched_at_its_location() {
    let app = app();
    let response = send_raw(&app, "POST", "/books", Some(&dune().to_string())).await;
    let location = response.headers()[header::LOCATION]
        .to_str()
        .unwrap()
        .to_owned();
    let (status, created) = read(response).await;
    assert_eq!(status, StatusCode::CREATED);

    let mut expected = dune();
    expected["id"] = created["id"].clone();
    assert!(created["id"].is_i64());
    assert_eq!(created, expected);
    assert_eq!(location, format!("/books/{}", created["id"]));

    let (status, fetched) = send(&app, "GET", &location, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn year_and_isbn_are_optional() {
    let body = json!({"title": "Beowulf", "author": "Unknown"});
    let (status, book) = send(&app(), "POST", "/books", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(book["year"], Value::Null);
    assert_eq!(book["isbn"], Value::Null);
}

#[tokio::test]
async fn title_and_author_are_required_on_create_and_update() {
    let app = app();
    let id = create(&app, dune()).await;
    let book_uri = format!("/books/{id}");

    for (method, uri) in [("POST", "/books"), ("PUT", book_uri.as_str())] {
        for (body, invalid) in [
            (json!({"author": "A"}), vec!["title"]),
            (json!({"title": "T"}), vec!["author"]),
            (
                json!({"title": "  ", "author": null}),
                vec!["author", "title"],
            ),
        ] {
            let (status, error) = send(&app, method, uri, Some(body.clone())).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {body}");
            let fields: Vec<_> = error["fields"].as_object().unwrap().keys().collect();
            assert_eq!(fields, invalid, "{method} {body}");
        }
    }

    // Nothing was created or modified.
    let mut expected = dune();
    expected["id"] = json!(id);
    let (_, books) = send(&app, "GET", "/books", None).await;
    assert_eq!(books, json!([expected]));
}

#[tokio::test]
async fn unreadable_bodies_are_rejected_with_json_errors() {
    let app = app();
    for body in ["{not json", "", r#"{"title":"T","author":"A","year":"x"}"#] {
        let (status, error) = read(send_raw(&app, "POST", "/books", Some(body)).await).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
        assert!(error["error"].is_string());
    }

    let (status, error) = send(&app, "POST", "/books", None).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(error["error"].is_string());
}

#[tokio::test]
async fn list_can_be_filtered_by_author() {
    let app = app();
    assert_eq!(
        send(&app, "GET", "/books", None).await,
        (StatusCode::OK, json!([]))
    );

    create(&app, dune()).await;
    create(&app, json!({"title": "Emma", "author": "Jane Austen"})).await;
    create(
        &app,
        json!({"title": "Persuasion", "author": "Jane Austen"}),
    )
    .await;

    for (uri, expected) in [
        ("/books", vec!["Dune", "Emma", "Persuasion"]),
        ("/books?author=", vec!["Dune", "Emma", "Persuasion"]),
        ("/books?author=Jane%20Austen", vec!["Emma", "Persuasion"]),
        ("/books?author=jane+austen", vec!["Emma", "Persuasion"]),
        ("/books?author=Jane", vec![]),
        ("/books?author='%20OR%20'1'='1", vec![]),
    ] {
        let (status, books) = send(&app, "GET", uri, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        let titles: Vec<_> = books
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, expected, "{uri}");
    }
}

#[tokio::test]
async fn update_replaces_the_whole_book() {
    let app = app();
    let id = create(&app, dune()).await;
    let other = create(&app, dune()).await;
    let uri = format!("/books/{id}");

    let body = json!({"title": "Dune Messiah", "author": "F. Herbert", "year": 1969});
    let expected = json!({
        "id": id, "title": "Dune Messiah", "author": "F. Herbert", "year": 1969, "isbn": null
    });
    let (status, updated) = send(&app, "PUT", &uri, Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated, expected);
    assert_eq!(send(&app, "GET", &uri, None).await.1, expected);

    let (_, untouched) = send(&app, "GET", &format!("/books/{other}"), None).await;
    assert_eq!(untouched["title"], "Dune");
}

#[tokio::test]
async fn delete_removes_only_that_book() {
    let app = app();
    let id = create(&app, dune()).await;
    let other = create(&app, dune()).await;
    let uri = format!("/books/{id}");

    assert_eq!(
        send(&app, "DELETE", &uri, None).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(send(&app, "GET", &uri, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        send(&app, "DELETE", &uri, None).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, _) = send(&app, "GET", &format!("/books/{other}"), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_books_and_bad_requests_get_json_errors() {
    let app = app();
    for (method, uri, body, expected) in [
        ("GET", "/books/999", None, StatusCode::NOT_FOUND),
        ("PUT", "/books/999", Some(dune()), StatusCode::NOT_FOUND),
        ("DELETE", "/books/999", None, StatusCode::NOT_FOUND),
        ("GET", "/books/abc", None, StatusCode::BAD_REQUEST),
        ("GET", "/nope", None, StatusCode::NOT_FOUND),
        ("PATCH", "/books", None, StatusCode::METHOD_NOT_ALLOWED),
    ] {
        let (status, error) = send(&app, method, uri, body).await;
        assert_eq!(status, expected, "{method} {uri}");
        assert!(error["error"].is_string(), "{method} {uri}");
    }
}

#[tokio::test]
async fn books_survive_reopening_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("books.db");

    let id = create(&router(Store::open(&path).unwrap()), dune()).await;

    let reopened = router(Store::open(&path).unwrap());
    let (status, book) = send(&reopened, "GET", &format!("/books/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(book["title"], "Dune");
}
