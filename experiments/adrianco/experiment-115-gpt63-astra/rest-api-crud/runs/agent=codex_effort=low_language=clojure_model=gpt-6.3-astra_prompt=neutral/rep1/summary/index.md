# Architecture Summary — rest-api-crud (clojure / gpt-6.3-astra / codex / neutral / rep1)

A single-namespace Ring/Compojure REST service backed by SQLite, plus one test namespace.

## Modules

| File | Namespace | Role |
|------|-----------|------|
| `books.clj` (71 loc) | `books` | Whole service: DB setup, JSON response helpers, validation, CRUD handlers, Jetty entry point. |
| `books_test.clj` (54 loc) | `books-test` | Ring-level integration tests against an in-process app bound to a temp SQLite file. |
| `deps.edn` (8 loc) | — | tools.deps manifest; `:test` alias runs `books-test/-main`. |

## Key interfaces

- `database [path]` — opens a JDBC SQLite db map and ensures the `books` table (id autoincrement, title/author NOT NULL, year, isbn).
- `response [status data]` — uniform JSON response with `Content-Type: application/json`.
- `save-book [db id body]` — shared create/update path: parses JSON body (rejecting trailing/extra data and non-objects), validates `title`/`author` as nonblank strings and `year`/`isbn` types, then `INSERT … RETURNING *` (201) or `UPDATE … RETURNING *` (200, 404 if absent).
- `book-result [db status query]` — runs a query that `RETURNING *`s a row; 404 when no row (used by get-by-id, update, delete).
- `app [db]` — Compojure routes wrapped in `wrap-params`, with a top-level try/catch mapping uncaught exceptions to a 500.

## Request flow

`-main` → `run-jetty` on `app(database(DB_PATH|books.db))`, port `PORT|3000`.
Routes: `GET /health`, `GET /books` (optional `?author=` exact filter), `POST /books`, `GET /books/:id`, `PUT /books/:id`, `DELETE /books/:id`, catch-all `ANY *` → 404.

## Persistence

SQLite via `org.xerial/sqlite-jdbc` + `clojure.java.jdbc`. `RETURNING *` used throughout so create/update/delete echo the affected row and distinguish found vs. missing in one round trip. Tests use a fresh temp `.db` per test via `use-fixtures`.
