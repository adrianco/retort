use axum::{body::Body, http::{Request, StatusCode}, Router};
use book_api::create_app;
use http_body_util::BodyExt;
use tower::ServiceExt;

fn app() -> Router { create_app(":memory:") }

async fn body_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn json_req(app: Router, method: &str, uri: &str, body: Option<serde_json::Value>) -> axum::response::Response {
    let builder = Request::builder().method(method).uri(uri);
    let req = if let Some(b) = body {
        builder.header("content-type", "application/json")
            .body(Body::from(serde_json::to_string(&b).unwrap()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    app.oneshot(req).await.unwrap()
}

#[tokio::test]
async fn health_returns_ok() {
    let resp = json_req(app(), "GET", "/health", None).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["status"], "ok");
}

#[tokio::test]
async fn create_list_get_and_author_filter() {
    let app = app();
    let resp = json_req(app.clone(), "POST", "/books", Some(serde_json::json!({
        "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"
    }))).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created = body_json(resp).await;
    assert_eq!(created["title"], "Dune");
    let id = created["id"].as_i64().unwrap();

    let resp = json_req(app.clone(), "POST", "/books", Some(serde_json::json!({
        "title": "Neuromancer", "author": "William Gibson", "year": 1984
    }))).await;
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = json_req(app.clone(), "GET", &format!("/books/{id}"), None).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["author"], "Frank Herbert");

    let resp = json_req(app.clone(), "GET", "/books?author=Frank%20Herbert", None).await;
    let list = body_json(resp).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["title"], "Dune");

    let resp = json_req(app.clone(), "GET", "/books", None).await;
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 2);

    let resp = json_req(app, "GET", "/books/99999", None).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn validation_rejects_missing_title_or_author() {
    let app = app();
    for payload in [
        serde_json::json!({"author": "Someone"}),
        serde_json::json!({"title": "Title only"}),
        serde_json::json!({"title": "  ", "author": "Someone"}),
        serde_json::json!({"title": "T", "author": ""}),
    ] {
        let resp = json_req(app.clone(), "POST", "/books", Some(payload)).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "payload should fail");
    }
    // Optional fields may be omitted.
    let resp = json_req(app, "POST", "/books", Some(serde_json::json!({"title": "T", "author": "A"}))).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn update_and_delete_book() {
    let app = app();
    let resp = json_req(app.clone(), "POST", "/books", Some(serde_json::json!({
        "title": "Old", "author": "Author", "year": 2000
    }))).await;
    let id = body_json(resp).await["id"].as_i64().unwrap();

    let resp = json_req(app.clone(), "PUT", &format!("/books/{id}"), Some(serde_json::json!({
        "title": "New", "author": "Author2", "year": 2020, "isbn": "123"
    }))).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let updated = body_json(resp).await;
    assert_eq!(updated["title"], "New");
    assert_eq!(updated["isbn"], "123");

    let resp = json_req(app.clone(), "PUT", "/books/99999", Some(serde_json::json!({
        "title": "X", "author": "Y"
    }))).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    let resp = json_req(app.clone(), "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    let resp = json_req(app.clone(), "GET", &format!("/books/{id}"), None).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = json_req(app, "DELETE", &format!("/books/{id}"), None).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn data_persists_across_app_instances_on_file_db() {
    let path = std::env::temp_dir().join(format!("book-api-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    {
        let resp = json_req(create_app(path.to_str().unwrap()), "POST", "/books",
            Some(serde_json::json!({"title": "Persisted", "author": "A"}))).await;
        assert_eq!(resp.status(), StatusCode::CREATED);
    }
    let resp = json_req(create_app(path.to_str().unwrap()), "GET", "/books", None).await;
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 1);
    let _ = std::fs::remove_file(&path);
}
