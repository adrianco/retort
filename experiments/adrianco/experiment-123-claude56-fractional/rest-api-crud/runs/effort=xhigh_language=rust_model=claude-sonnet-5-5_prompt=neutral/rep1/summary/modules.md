# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; builds the axum router and wires routes to handlers | `app()`, `MAX_BODY_BYTES`, re-exports `Db` |
| src/main.rs | Binary entrypoint; reads env config, opens DB, binds TCP, graceful shutdown | `main()` |
| src/handlers.rs | HTTP handlers (parse → validate → call `Db` → JSON) | `health`, `create_book`, `list_books`, `get_book`, `update_book`, `delete_book`, `not_found`, `method_not_allowed` |
| src/models.rs | Book data types and request-body validation | `Book`, `BookInput`, `BookInput::from_json` |
| src/db.rs | SQLite persistence (rusqlite behind a mutex, on tokio blocking pool) | `Db`, `Db::open`, `Db::open_in_memory`, `insert`, `get`, `list`, `update`, `delete`, `ping` |
| src/error.rs | API error type and its mapping to JSON HTTP responses | `ApiError`, `ApiError::status`, `IntoResponse` impl |
| tests/api.rs | End-to-end API tests (in-process router + one real TCP server) | 15 `#[tokio::test]` functions |
