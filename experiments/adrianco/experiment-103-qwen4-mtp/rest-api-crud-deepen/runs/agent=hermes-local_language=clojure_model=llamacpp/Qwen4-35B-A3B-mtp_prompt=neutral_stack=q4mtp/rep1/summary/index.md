# Architecture summary: book-api (Clojure)

A small Compojure/Ring REST service over a SQLite file, in three namespaces.

## Modules

- **`book-api.core`** (`src/book_api/core.clj`) — routing + middleware + Jetty entry point.
  - `app-handler` wires Compojure routes (`/health`, CRUD on `/books`) through a
    middleware stack: `wrap-json-404` → `wrap-parse-body` → `wrap-keyword-params`
    → `wrap-params` → `wrap-exceptions`.
  - `wrap-parse-body` decodes the JSON body for POST/PUT into `:body-params`,
    rejecting empty bodies, malformed JSON, and non-object JSON with a 400.
  - `wrap-exceptions` turns uncaught exceptions into JSON 500s; `wrap-json-404`
    turns a non-matching route (Compojure `nil`) into a JSON 404.
  - `-main` reads `PORT`/`BOOKS_DB` from env, inits the DB, runs Jetty.

- **`book-api.handlers`** (`src/book_api/handlers.clj`) — pure Ring handlers of
  `(db request & args)`.
  - `json-response`/`error-response` helpers set `Content-Type: application/json`.
  - `validate-book` enforces required non-blank `title`/`author`, integer `year`,
    string `isbn`; trims strings.
  - `parse-id` accepts only positive integers (rejects `0`, `abc` → 400).
  - CRUD handlers map to 201 (+`Location`), 200, 204, 400, 404, 500 as appropriate.

- **`book-api.db`** (`src/book_api/db.clj`) — SQLite persistence via
  `clojure.java.jdbc` + `org.xerial/sqlite-jdbc`.
  - `books` table with autoincrement id; `init-db!` is idempotent.
  - `create-book!` inserts and reads back the row in one transaction
    (`last_insert_rowid()` is per-connection).
  - `list-books` optionally filters by author with a `LIKE … ESCAPE '\'`
    substring match that escapes user `%`/`_` wildcards.
  - `update-book!` is a full replacement; `delete-book!` returns a boolean.

## Tests

`test/book_api/handlers_test.clj` — 9 integration tests driving the full app via
`ring-mock` against a fresh temp SQLite DB per test. `test_runner.clj` runs the
suite and exits nonzero on any failure/error. No skipped or disabled tests.

## Flow

HTTP request → middleware (params, JSON body parse) → Compojure route → handler
→ `book-api.db` (JDBC/SQLite) → JSON response.
