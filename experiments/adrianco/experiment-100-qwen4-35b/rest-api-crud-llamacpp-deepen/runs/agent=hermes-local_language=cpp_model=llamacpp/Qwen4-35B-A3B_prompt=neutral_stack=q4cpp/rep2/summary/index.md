# Run summary — rest-api-crud (C++)

**Surface.** A REST API for a book collection: CRUD over `/books`, an `?author=`
list filter, a `/health` probe, SQLite persistence, JSON bodies with HTTP status
codes, and input validation. Implemented in C++17 with two vendored, header/single-file
dependencies (cpp-httplib for the server, cJSON for JSON) so the build is hermetic.

See `modules.md` for the module map and `interfaces.md` for the HTTP + storage contracts.

## Architecture at a glance

- **`main.cpp`** — CLI entry point. Parses `--port/--host/--db` flags and
  `BOOKS_PORT`/`BOOKS_DB` env vars, constructs a `BookStore`, builds the server
  via `make_server`, and listens.
- **`book_server.cpp`** — all HTTP routing. One `make_server(BookStore&)` factory
  wires every route as a lambda over the store; a shared error handler guarantees
  every error response is JSON. Path-id parsing is centralised in `parse_book_id`.
- **`book_store.{h,cpp}`** — SQLite persistence behind a mutex (httplib is
  thread-per-connection). Prepared statements for list/get/create/update/remove;
  schema auto-created on open; `healthy()` runs `SELECT 1`.
- **`json_book.{h,cpp}`** — parse/validate request bodies and serialize responses
  with cJSON. Required-string validation for title/author, optional typed year/isbn.
- **`tests/test_book_api.cpp`** — 12 test cases / 220 assertions: store unit, JSON
  unit, plus real-socket integration tests (ephemeral port + temp DB per test).

## Flow

`client → httplib::Server (book_server) → BookStore (SQLite) ` and back out through
`json_book` serialization. Validation and id-parsing short-circuit to JSON error
responses before the store is touched.
