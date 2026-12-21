use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let db_path = std::env::var("BOOKS_DB").unwrap_or_else(|_| "books.db".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let app = book_api::create_app(&db_path);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("Book API listening on http://{addr} (db: {db_path})");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind");
    axum::serve(listener, app).await.expect("server error");
}
