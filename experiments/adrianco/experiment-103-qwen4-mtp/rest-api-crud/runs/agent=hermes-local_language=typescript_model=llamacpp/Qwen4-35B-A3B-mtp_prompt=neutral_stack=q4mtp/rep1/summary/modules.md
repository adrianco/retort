# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/store.ts | SQLite persistence layer over `node:sqlite` | `BookStore`, `Book`, `BookInput` |
| src/app.ts | Express app factory: routing, validation, JSON error handling | `createApp(store)` |
| src/server.ts | Entry point: env config (`PORT`/`DB_PATH`), listen, graceful shutdown | (module main) |
| test/books.test.ts | Integration tests over real HTTP on an ephemeral port | 19 `test()` functions |
