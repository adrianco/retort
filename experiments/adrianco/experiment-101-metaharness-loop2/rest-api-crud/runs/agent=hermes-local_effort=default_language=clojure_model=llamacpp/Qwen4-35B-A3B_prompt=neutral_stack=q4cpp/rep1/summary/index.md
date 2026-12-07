# Architecture Summary — book-api (Clojure)

A small Compojure/Ring REST service over a SQLite-backed book collection,
cleanly split into three namespaces with the db spec injected everywhere
(so tests can point it at a throwaway file).

## Modules

| Namespace | File | Responsibility |
|-----------|------|----------------|
| `book-api.db` | `src/book_api/db.clj` | SQLite persistence via `clojure.java.jdbc` + `sqlite-jdbc`: `init-db!`, `insert-book!`, `fetch-books`/`fetch-book`, `update-book!`, `delete-book!`. Case-insensitive substring author filter with `LIKE` wildcard escaping; insert uses a transaction so `last_insert_rowid()` shares the connection. |
| `book-api.handlers` | `src/book_api/handlers.clj` | Pure Ring handlers of `(db, request)`: validation (title/author required non-blank, year integer), JSON responses, status semantics (201+Location, 200, 204, 400, 404). |
| `book-api.core` | `src/book_api/core.clj` | Wires it together: Compojure routes, middleware chain (`wrap-params` → `wrap-keyword-params` → `parse-json-body`), JSON body decoding (400 on malformed/non-object), catch-all JSON 404 and 500, `-main` launching Jetty (`PORT`/`BOOKS_DB` env). |

## Request flow

`-main` → `app` builds the handler stack → request enters `wrap-exceptions`
→ `wrap-params`/`wrap-keyword-params` populate `:params` → `parse-json-body`
merges a decoded JSON object into `:params` → Compojure routes dispatch to a
handler in `book-api.handlers` → handler calls `book-api.db` → JSON response.

## Tests

- `test/book_api/db_test.clj` — 6 unit tests of the persistence layer.
- `test/book_api/handlers_test.clj` — 11 integration tests driving the full
  app through `ring-mock`.
- `test/book_api/fixtures.clj` — fresh temp SQLite file per test.
- `test/book_api/test_runner.clj` — entry point; exits non-zero on failure.

17 `deftest` / 100 `is` assertions; `test_coverage=1.0` (build + all tests passed).
