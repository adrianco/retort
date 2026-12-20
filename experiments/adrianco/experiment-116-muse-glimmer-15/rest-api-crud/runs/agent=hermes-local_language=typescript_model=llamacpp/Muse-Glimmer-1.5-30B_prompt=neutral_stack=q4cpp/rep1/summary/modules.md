# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/index.ts | Process entry: wires store + app, starts HTTP server, graceful shutdown | top-level bootstrap, `shutdown()` |
| src/app.ts | Express app factory, route handlers, validation helpers, error middleware | `createApp(store)` |
| src/store.ts | SQLite-backed persistence via Node's `node:sqlite` | `BookStore`, `Book`, `NewBook`, `BookUpdate` |
| test/books.test.ts | `node:test` integration tests over a live server + in-memory DB | 8 test cases |
