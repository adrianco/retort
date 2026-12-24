# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary: opens the store, binds a TCP listener, serves the router with graceful Ctrl-C shutdown | `main()` |
| src/lib.rs | Crate root: wires the modules and re-exports the public surface | `router`, `Book`, `BookInput`, `NewBook`, `Store` |
| src/api.rs | axum router and the six HTTP handlers; off-executor blocking via `spawn_blocking` | `router()`, `health`, `list_books`, `create_book`, `get_book`, `update_book`, `delete_book` |
| src/model.rs | `Book`/`BookInput`/`NewBook` types and request validation (collect-all-errors) | `Book`, `BookInput`, `NewBook`, `BookInput::validate` |
| src/store.rs | SQLite persistence via rusqlite (bundled); schema creation, CRUD, author-filtered list, ping | `Store::open`, `Store::in_memory`, `create`, `list`, `get`, `update`, `delete`, `ping` |
| src/error.rs | `ApiError` enum → JSON error responses with correct status codes; `From` impls for axum rejections | `ApiError` |
| tests/api.rs | Black-box integration tests exercising every route via `tower::oneshot` | 10 `#[tokio::test]` functions |
