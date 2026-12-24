use std::env;

use books_api::{Store, router};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".into());
    let addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());

    let store = Store::open(&db_path)?;
    let listener = TcpListener::bind(&addr).await?;
    println!(
        "listening on http://{} (database: {db_path})",
        listener.local_addr()?
    );

    axum::serve(listener, router(store))
        .with_graceful_shutdown(async {
            if let Err(e) = tokio::signal::ctrl_c().await {
                eprintln!("cannot listen for Ctrl-C: {e}");
                std::future::pending::<()>().await;
            }
        })
        .await?;
    Ok(())
}
