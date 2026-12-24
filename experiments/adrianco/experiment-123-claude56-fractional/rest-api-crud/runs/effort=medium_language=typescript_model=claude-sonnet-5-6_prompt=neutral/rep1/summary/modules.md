# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/app.ts | Express app factory, route handlers | `createApp(store)` |
| src/db.ts | SQLite store (node:sqlite), CRUD + schema | `createStore(path)`, `Book`, `Store` |
| src/validation.ts | Request-body validation for book input | `validateBook(body)`, `BookInput`, `ValidationResult` |
| src/server.ts | Process entry: wires store + app, listens, graceful shutdown | (top-level, reads `PORT`/`DB_PATH`) |
| test/books.test.ts | node:test integration tests over a live server | 5 test functions |
