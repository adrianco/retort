# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/app.ts | Express app factory, all route handlers, validation, JSON error middleware | `createApp(store)` |
| src/store.ts | SQLite persistence via `node:sqlite`; `BookStore` interface + impl | `BookStore`, `SqliteBookStore`, `Book` |
| src/server.ts | Entry point; wires store to app and listens (`PORT`/`DB_PATH` env) | module side-effect `listen` |
| tests/books.test.js | node:test integration suite over the built `dist/` | 8 test functions |
