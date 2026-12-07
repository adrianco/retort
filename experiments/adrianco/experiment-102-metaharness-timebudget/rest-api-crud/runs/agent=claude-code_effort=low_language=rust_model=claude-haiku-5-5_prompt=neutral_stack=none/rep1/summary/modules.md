# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entry: opens the store, binds a TCP listener, serves the router | `main` |
| src/lib.rs | HTTP layer: router wiring and all route handlers | `app`, `AppState`, `health`, `list_books`, `create_book`, `get_book`, `update_book`, `delete_book` |
| src/db.rs | SQLite-backed persistence (rusqlite) | `Store::open`, `Store::open_in_memory`, `insert`, `get`, `list`, `update`, `delete` |
| src/book.rs | Domain types and input validation (required fields, year range, ISBN checksum) | `Book`, `BookInput`, `ValidBook`, `validate`, `normalize_isbn` + 6 unit tests |
| src/error.rs | `AppError` enum and its HTTP/JSON `IntoResponse` mapping | `AppError`, `From<rusqlite::Error>`, `IntoResponse` |
| tests/api.rs | Integration tests driving the router via `tower::oneshot` | 13 `#[tokio::test]` functions |
