use book_api::handlers::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::var("BOOKS_DB").unwrap_or_else(|_| "books.db".to_string());
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());

    let db = book_api::store::init(&db_path)?;
    let app = book_api::app(AppState { db });

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    println!("book-api listening on http://{bind_addr} (database: {db_path})");
    axum::serve(listener, app).await?;
    Ok(())
}
