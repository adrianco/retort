# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entry: reads env config, opens DB, serves axum app with graceful shutdown | `main`, `shutdown_signal` |
| src/lib.rs | HTTP router and route handlers | `app`, `Db` (re-export) |
| src/db.rs | SQLite persistence over `rusqlite`, run on Tokio's blocking pool | `Db`, `Db::open`, `Db::in_memory`, `DbError` |
| src/model.rs | Book types and input validation | `Book`, `BookInput`, `NewBook`, `BookInput::validate` |
| src/error.rs | API error type rendered as JSON, with rejection conversions | `ApiError` |
| tests/api.rs | API integration tests | 8 `#[tokio::test]` functions |
