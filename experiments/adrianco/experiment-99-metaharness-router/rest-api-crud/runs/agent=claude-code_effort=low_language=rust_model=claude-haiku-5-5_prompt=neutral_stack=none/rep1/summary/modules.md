# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entry; reads env, opens DB, binds listener, serves router | `main()` |
| src/lib.rs | HTTP layer: router, handlers, `ApiError` → response mapping | `app()`, `ApiError`, `ListQuery`, `AppState` |
| src/db.rs | SQLite-backed storage (rusqlite), schema, CRUD, health ping | `Store` (`open`, `in_memory`, `ping`, `insert`, `get`, `list`, `update`, `delete`) |
| src/model.rs | Book data types + input/ISBN validation | `Book`, `BookPayload`, `NewBook`, `ValidationErrors`, `normalize_isbn` |
| tests/api.rs | End-to-end API integration tests via `tower::oneshot` | 6 `#[tokio::test]` functions |
