use std::env;

use books_api::{app, db::Store};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = env::var("BOOKS_DB").unwrap_or_else(|_| "books.db".to_string());
    let port: u16 = env::var("PORT")
        .unwrap_or_else(|_| "3000".to_string())
        .parse()?;

    let store = Store::open(&db_path).map_err(|e| format!("failed to open {db_path}: {e:?}"))?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("books-api listening on http://0.0.0.0:{port} (db: {db_path})");
    axum::serve(listener, app(store)).await?;
    Ok(())
}
