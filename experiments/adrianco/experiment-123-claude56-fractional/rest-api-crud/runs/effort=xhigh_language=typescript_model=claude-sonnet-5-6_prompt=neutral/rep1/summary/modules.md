# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | Process entry: reads env config, opens the DB, starts Express, wires signal shutdown | top-level script |
| src/app.ts | Express app factory, route handlers, ID parsing, JSON/content-type guards, error middleware | `createApp(books)` |
| src/repository.ts | SQLite persistence (`node:sqlite`), schema/index creation, CRUD + case-insensitive author key | `BookRepository`, `Book`, `BookInput` |
| src/validation.ts | Request-body validation/normalisation for title/author/year/isbn | `validateBook()`, `ValidationResult`, `MAX_*` consts |
| test/api.test.ts | HTTP integration tests over a live server + in-memory DB, plus a persistence test | 27 `it()` tests |
| test/validation.test.ts | Unit tests for `validateBook` | 7 `it()` tests |
