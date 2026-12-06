use std::sync::Arc;

use book_api::{app, create_repo};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());

    let repo = create_repo(&db_path)?;
    let state = Arc::new(repo);
    let router = app(state);

    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("book-api listening on http://{addr} (database: {db_path})");

    axum::serve(listener, router).await?;
    Ok(())
}
