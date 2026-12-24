# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; builds the axum router and shared state | `app()`, `AppState`, `Db` (re-export) |
| src/main.rs | Binary entrypoint; env config, listener, graceful shutdown | `main()`, `Config::from_env()`, `shutdown_signal()` |
| src/handlers.rs | HTTP handlers for every route | `health`, `list_books`, `create_book`, `get_book`, `update_book`, `delete_book`, `not_found`, `method_not_allowed` |
| src/db.rs | SQLite persistence behind a mutexed connection | `Db::open`, `Db::open_in_memory`, `create`, `list`, `get`, `update`, `delete`, `ping` |
| src/models.rs | Domain types | `Book`, `NewBook`, `BookPatch` |
| src/validation.rs | Request-body parsing & field validation | `parse_new_book`, `parse_book_patch`, `is_valid_isbn` |
| src/error.rs | API error type and JSON representation | `ApiError`, `FieldError` |
| tests/api.rs | End-to-end HTTP tests through the router | 15 `#[tokio::test]` functions |
