# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | axum router + async route handlers, DB locking | `app()`, `health`, `create_book`, `list_books`, `get_book`, `update_book`, `delete_book` |
| src/db.rs | SQLite persistence (schema + CRUD queries) | `init`, `insert`, `list`, `get`, `update`, `delete` |
| src/models.rs | Request/response types and input validation | `Book`, `BookInput`, `NewBook`, `BookInput::validate` |
| src/error.rs | `ApiError` enum rendered as `{"error": ...}` JSON | `ApiError`, rejection `From` impls |
| src/main.rs | Binary entry point: opens DB, binds listener, serves | `main` |
| tests/api.rs | API integration tests via `tower::oneshot` | 5 test functions |
