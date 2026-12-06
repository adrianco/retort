use std::net::SocketAddr;

use book_api::db::create_pool;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://book_api.db".to_string());

    let pool = create_pool(&database_url)
        .await
        .expect("Failed to create database pool");

    let app = book_api::routes::create_router(pool.into());

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    println!("Starting server on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind to port 8080");

    axum::serve(listener, app)
        .await
        .expect("Server failed");
}
