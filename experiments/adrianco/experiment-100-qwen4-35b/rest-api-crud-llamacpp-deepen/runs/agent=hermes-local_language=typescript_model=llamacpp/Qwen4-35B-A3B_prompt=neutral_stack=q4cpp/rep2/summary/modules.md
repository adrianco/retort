# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | Process entry: reads PORT/DB_PATH, starts Express, handles SIGINT/SIGTERM graceful shutdown | (top-level bootstrap) |
| src/app.ts | Express app factory, all route handlers, 404 + error middleware | `createApp(store)` |
| src/db.ts | SQLite data-access layer over `node:sqlite` DatabaseSync | `BookStore`, `Book`, `NewBook`, `BookUpdate` |
| src/validation.ts | Request-body validation/normalisation for create and update | `parseCreateBody()`, `parseUpdateBody()`, `ParseResult<T>` |
| tests/api.test.ts | HTTP integration tests + BookStore unit tests (node:test) | 16 `it()` across 2 `describe()` |
