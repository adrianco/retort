use book_api::{app, db::Store};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::var("BOOKS_DB").unwrap_or_else(|_| "books.db".to_string());
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());

    let store = Store::open(&db_path)?;
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    println!("book-api listening on http://{} (db: {db_path})", listener.local_addr()?);

    axum::serve(listener, app(store)).await?;
    Ok(())
}
