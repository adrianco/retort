use std::{env, error::Error};

use rusqlite::Connection;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let db_path = env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".into());
    let addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());

    let app = books_api::app(Connection::open(&db_path)?)?;
    let listener = TcpListener::bind(&addr).await?;
    println!(
        "listening on http://{} (database: {db_path})",
        listener.local_addr()?
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
