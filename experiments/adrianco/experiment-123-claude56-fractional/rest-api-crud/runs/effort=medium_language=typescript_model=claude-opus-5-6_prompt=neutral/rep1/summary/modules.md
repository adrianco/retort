# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/store.ts | SQLite persistence via `node:sqlite`; schema + CRUD | `BookStore`, `Book`, `BookInput` |
| src/validation.ts | Full-book input validation shared by POST/PUT | `validateBook()`, `ValidationResult` |
| src/app.ts | Express 5 app, routes, error handling | `createApp(store)` |
| src/server.ts | Process entry: binds port, wires store, graceful shutdown | (top-level) |
| test/api.test.ts | `node:test` integration + persistence tests | 8 `describe` blocks, ~20 cases |
