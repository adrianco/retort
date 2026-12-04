use book_api::{app, db::Store};

#[tokio::main]
async fn main() {
    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".to_string());
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());

    let store = Store::open(&db_path).expect("failed to open database");
    let listener = tokio::net::TcpListener::bind(format!("{host}:{port}"))
        .await
        .expect("failed to bind address");
    println!(
        "book-api listening on http://{} (database: {db_path})",
        listener.local_addr().expect("local addr")
    );
    axum::serve(listener, app(store))
        .await
        .expect("server error");
}
