# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | Entry point: reads `PORT`/`DATABASE_PATH`, starts the HTTP server, wires graceful shutdown | top-level script |
| src/app.ts | Express app factory, route handlers, and JSON error handler | `createApp(books)` |
| src/repository.ts | SQLite-backed storage via `node:sqlite` (prepared statements) | `BookRepository`, `Book` |
| src/validation.ts | Request-body and path-id validation | `validateBook()`, `parseId()`, `BookInput`, `FieldError` |
| test/api.test.ts | API tests over a real HTTP server with an in-memory DB | 1 top-level `it` + 8 `describe` groups (~30+ cases incl. parameterized loops) |
| test/repository.test.ts | On-disk persistence test (dir creation + reopen) | 1 test |
