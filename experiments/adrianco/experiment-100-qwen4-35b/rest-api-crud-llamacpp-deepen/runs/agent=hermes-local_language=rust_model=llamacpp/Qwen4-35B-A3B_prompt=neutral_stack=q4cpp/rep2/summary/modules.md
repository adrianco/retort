# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entrypoint; reads `BOOKS_DB` / `BIND_ADDR`, serves the router | `main` |
| src/lib.rs | Library root re-exporting the router so tests drive it in-process | `app`, `AppState` |
| src/handlers.rs | HTTP handlers and routing | `app`, `AppState`, `health`, `create_book`, `list_books`, `get_book`, `update_book`, `delete_book`, `ListParams` |
| src/models.rs | Book data models and title/author validation | `Book`, `BookInput`, `ValidatedBookInput`, `BookInput::validate` (5 unit tests) |
| src/store.rs | SQLite schema and queries behind `Arc<Mutex<Connection>>` | `Db`, `init`, `create`, `list`, `get`, `update`, `delete` (3 unit tests) |
| src/error.rs | Application error mapped to JSON HTTP responses | `AppError` |
| tests/api.rs | End-to-end HTTP integration tests via `tower::ServiceExt::oneshot` | 9 test functions |
