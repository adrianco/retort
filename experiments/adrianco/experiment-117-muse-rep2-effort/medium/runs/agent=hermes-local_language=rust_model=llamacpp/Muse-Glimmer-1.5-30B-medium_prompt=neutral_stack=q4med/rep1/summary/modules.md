# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Axum app factory, all route handlers, validation, SQLite init | `create_app()`, `init_db()`, `Book`, `CreateBook`, `AppState` |
| src/main.rs | Binary entry point; binds TCP listener, reads `PORT`/`BOOKS_DB` env | `main()` |
| tests/api.rs | Integration tests driving the router via `tower::oneshot` | 4 `#[tokio::test]` functions |
