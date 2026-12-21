use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn test_app(name: &str) -> axum::Router {
    let path = std::env::temp_dir().join(format!(
        "book-api-test-{name}-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    // Clean any stale file from a previous run with same name (unlikely)
    let _ = std::fs::remove_file(&path);
    book_api::create_app(path.to_str().unwrap())
}

async fn body_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn post_book(app: &axum::Router, body: serde_json::Value) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/books")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn health_and_full_crud_flow() {
    let app = test_app("crud");

    // Health
    let resp = app
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["status"], "ok");

    // Create
    let resp = post_book(
        &app,
        serde_json::json!({"title":"Pride and Prejudice","author":"Jane Austen","year":1813,"isbn":"978-0141439538"}),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created = body_json(resp).await;
    assert_eq!(created["title"], "Pride and Prejudice");
    assert_eq!(created["author"], "Jane Austen");
    let id = created["id"].as_i64().unwrap();

    // Get by id
    let resp = app
        .clone()
        .oneshot(
            Request::get(format!("/books/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["id"], id);

    // Get missing
    let resp = app
        .clone()
        .oneshot(Request::get("/books/999999").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Update
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/books/{id}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"title":"Emma","author":"Jane Austen","year":1816})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated = body_json(resp).await;
    assert_eq!(updated["title"], "Emma");
    assert_eq!(updated["year"], 1816);
    assert!(updated["isbn"].is_null());

    // Delete, then 404
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/books/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    let resp = app
        .clone()
        .oneshot(
            Request::get(format!("/books/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Delete missing -> 404
    let resp = app
        .clone()
        .oneshot(
            Request::delete(format!("/books/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn validation_requires_title_and_author() {
    let app = test_app("validation");
    for body in [
        serde_json::json!({"author": "Someone"}),
        serde_json::json!({"title": "Only Title"}),
        serde_json::json!({"title": "  ", "author": "Someone"}),
        serde_json::json!({"title": "T", "author": ""}),
        serde_json::json!({"title": "T", "author": "A", "year": -1}),
    ] {
        let resp = post_book(&app, body).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        assert!(body_json(resp).await.get("error").is_some());
    }
    // Minimal valid book (year/isbn optional) succeeds
    let resp = post_book(&app, serde_json::json!({"title":"T","author":"A"})).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    // PUT validation also applies
    let created = body_json(resp).await;
    let id = created["id"].as_i64().unwrap();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/books/{id}"))
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"author": "A"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn list_and_author_filter() {
    let app = test_app("filter");
    for (title, author) in [
        ("Pride and Prejudice", "Jane Austen"),
        ("Emma", "Jane Austen"),
        ("Frankenstein", "Mary Shelley"),
    ] {
        let resp = post_book(&app, serde_json::json!({"title": title, "author": author})).await;
        assert_eq!(resp.status(), StatusCode::CREATED);
    }
    let resp = app
        .clone()
        .oneshot(Request::get("/books").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 3);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/books?author=Jane%20Austen")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let filtered = body_json(resp).await;
    assert_eq!(filtered.as_array().unwrap().len(), 2);
    assert!(filtered
        .as_array()
        .unwrap()
        .iter()
        .all(|b| b["author"] == "Jane Austen"));

    let resp = app
        .clone()
        .oneshot(
            Request::get("/books?author=Nobody")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn persistence_across_app_instances() {
    let path = std::env::temp_dir().join(format!(
        "book-api-persist-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    let app = book_api::create_app(path.to_str().unwrap());
    let resp = post_book(
        &app,
        serde_json::json!({"title":"Dune","author":"Frank Herbert","year":1965}),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    drop(app);
    // Reopen same DB file: row must survive (real SQLite storage, not in-memory).
    let app2 = book_api::create_app(path.to_str().unwrap());
    let resp = app2
        .clone()
        .oneshot(Request::get("/books").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let books = body_json(resp).await;
    assert_eq!(books.as_array().unwrap().len(), 1);
    assert_eq!(books[0]["title"], "Dune");
    let _ = std::fs::remove_file(&path);
}
