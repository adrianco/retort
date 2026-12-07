use books_api::{app, db::Store, AppState};

#[tokio::main]
async fn main() {
    let db_path = std::env::var("BOOKS_DB_PATH").unwrap_or_else(|_| "books.db".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());

    let store = Store::open(&db_path).expect("failed to open SQLite database");
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}"))
        .await
        .expect("failed to bind listener");
    println!("books-api listening on http://{}", listener.local_addr().unwrap());

    axum::serve(listener, app(AppState::new(store)))
        .await
        .expect("server error");
}
