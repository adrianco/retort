use std::error::Error;
use std::io::IsTerminal;

use book_api::{Db, app};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// Runtime configuration, read from environment variables.
struct Config {
    host: String,
    port: u16,
    database_path: String,
}

impl Config {
    fn from_env() -> Result<Self, String> {
        let var =
            |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_owned());
        let port = var("PORT", "3000");
        Ok(Self {
            host: var("HOST", "127.0.0.1"),
            port: port
                .parse()
                .map_err(|_| format!("invalid PORT '{port}': expected 0-65535"))?,
            database_path: var("DATABASE_PATH", "books.db"),
        })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_ansi(std::io::stdout().is_terminal())
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("book_api=info,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;
    let db = Db::open(&config.database_path)
        .map_err(|err| format!("cannot open database '{}': {err}", config.database_path))?;
    let listener = TcpListener::bind((config.host.as_str(), config.port))
        .await
        .map_err(|err| format!("cannot bind {}:{}: {err}", config.host, config.port))?;

    tracing::info!(
        address = %listener.local_addr()?,
        database = %config.database_path,
        "book API listening"
    );
    axum::serve(listener, app(db))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    tracing::info!("shut down cleanly");
    Ok(())
}

/// Resolve when the process receives Ctrl+C or (on Unix) SIGTERM.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
