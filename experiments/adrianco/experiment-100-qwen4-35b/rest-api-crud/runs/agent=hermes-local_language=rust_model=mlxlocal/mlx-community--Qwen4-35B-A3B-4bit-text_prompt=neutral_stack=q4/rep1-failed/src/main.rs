//! Binary entry point: starts the Book API server.

use book_api::{app_from_env, AppState};

#[tokio::main]
async fn main() {
    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".to_string());
    let db = book_api::db::Database::new(&db_path).expect("failed to initialize database");

    let state = AppState {
        db: std::sync::Arc::new(db),
    };

    let app = book_api::create_app(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{port}");
    let listener = std::net::TcpListener::bind(&addr)
        .unwrap_or_else(|e| panic!("failed to bind to {addr}: {e}"));

    println!("starting server on http://{addr}");

    axum::serve(listener, app)
        .await
        .expect("server error");
}