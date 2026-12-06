# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | Process entry point: init DB, create app, listen on PORT (default 3000) | top-level script |
| src/app.ts | Express app factory: /health, mounts book router, 404 + error handlers | `createApp()` |
| src/db.ts | better-sqlite3 connection + schema init (WAL, DB_PATH configurable) | `getDb()`, `closeDb()`, `resetDb()` |
| src/repository.ts | CRUD data-access layer over the `books` table | `createBook`, `getAllBooks`, `getBookById`, `updateBook`, `deleteBook` |
| src/routes/books.ts | Express router with request validation and status codes | `router` (default export) |
| src/types.ts | Shared interfaces | `Book`, `CreateBookInput`, `UpdateBookInput` |
| tests/books.test.ts | CRUD + filter + validation + 404 integration tests | 18 test cases |
| tests/health.test.ts | Health-check integration test | 1 test case |
