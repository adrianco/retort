use std::{env, process};

use books_api::{Db, app};
use tokio::net::TcpListener;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    process::exit(1);
}

#[tokio::main]
async fn main() {
    let db_path = env::var("DATABASE_PATH").unwrap_or_else(|_| "books.db".to_string());
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = match env::var("PORT") {
        Ok(raw) => raw.parse().unwrap_or_else(|_| {
            fail(format!(
                "PORT must be a number between 0 and 65535, got {raw:?}"
            ))
        }),
        Err(_) => 8080,
    };

    let db = Db::open(&db_path)
        .unwrap_or_else(|e| fail(format!("cannot open database {db_path:?}: {e}")));
    let listener = TcpListener::bind((host.as_str(), port))
        .await
        .unwrap_or_else(|e| fail(format!("cannot bind {host}:{port}: {e}")));

    let addr = listener
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_default();
    println!("books_api listening on http://{addr} (database: {db_path})");

    axum::serve(listener, app(db))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap_or_else(|e| fail(format!("server error: {e}")));
}

/// Resolve on Ctrl-C (SIGINT) or, on Unix, SIGTERM.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    println!("shutting down");
}
