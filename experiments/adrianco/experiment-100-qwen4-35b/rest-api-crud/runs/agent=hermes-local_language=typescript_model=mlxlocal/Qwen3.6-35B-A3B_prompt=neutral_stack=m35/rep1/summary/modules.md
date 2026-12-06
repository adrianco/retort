# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/app.ts | Express app, all route handlers, validation, 404/error middleware | `app` (exported) |
| src/db.ts | better-sqlite3 connection, WAL pragma, `books` table DDL | `db` (default export) |
| src/server.ts | Server entry point, listens on `PORT`/3000 | — |
| tests/app.test.ts | supertest integration tests across all endpoints | 20 `it` cases in 6 `describe` blocks |
