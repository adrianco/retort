# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary: open DB, bind TCP, serve with graceful shutdown | `main` |
| src/lib.rs | Crate root; builds the axum `Router` | `app(db)` |
| src/handlers.rs | HTTP handlers for all routes + request parsing/validation glue | `health`, `create`, `list`, `get`, `update`, `delete`, `not_found`, `method_not_allowed` |
| src/model.rs | Domain types and input validation (+ unit tests) | `Book`, `BookInput`, `NewBook`, `BookInput::validate` |
| src/db.rs | SQLite persistence via rusqlite behind an `Arc<Mutex<Connection>>` | `Db::open`, `Db::open_in_memory`, `create`, `list`, `get`, `update`, `delete`, `ping` |
| src/error.rs | `ApiError` type, JSON error rendering, rejection conversions | `ApiError`, `IntoResponse`/`From` impls |
| tests/api.rs | Integration tests driving the router via `tower::oneshot` | 9 test functions |
