# Book API — Objective-C REST Service

A dependency-free REST API for managing a book collection, written in
Objective-C. It uses Foundation for JSON/HTTP plumbing, BSD sockets for the
HTTP server, and SQLite (libsqlite3, bundled with macOS) for storage. No
third-party packages or Xcode project required — just `make`.

## Requirements

- macOS with Xcode command-line tools (`clang`, `xcrun`, Foundation, SQLite)

## Build

```sh
make          # builds bin/bookapi
make test     # builds and runs the unit + integration test suite
```

## Run

```sh
make run
# or with options:
./bin/bookapi --port 8080 --host 127.0.0.1 --db books.db
```

Flags:

| Flag     | Default      | Meaning                                  |
|----------|--------------|------------------------------------------|
| `--port` | `8080`       | TCP port to listen on (`0` = ephemeral)  |
| `--host` | `127.0.0.1`  | Bind address; `*` binds all interfaces   |
| `--db`   | `books.db`   | SQLite database file (created if needed) |

The server shuts down cleanly on SIGINT/SIGTERM.

## Endpoints

All responses are JSON (`application/json`) except `204 No Content`.

| Method | Path          | Description                                    | Success |
|--------|---------------|------------------------------------------------|---------|
| GET    | `/health`     | Health check                                   | 200 `{"status":"ok"}` |
| GET    | `/books`      | List all books; optional `?author=` filter     | 200 array |
| POST   | `/books`      | Create a book                                  | 201 + `Location: /books/{id}` |
| GET    | `/books/{id}` | Fetch one book                                 | 200 |
| PUT    | `/books/{id}` | Replace a book (full update)                   | 200 |
| DELETE | `/books/{id}` | Delete a book                                  | 204 |

Error responses are `{"error": "<message>"}` with status 400 (validation),
404 (not found), 405 (wrong method, with `Allow` header), or 500 (storage).

### Book JSON

```json
{
  "id": 1,
  "title": "Dune",            // required, non-empty string
  "author": "Frank Herbert",  // required, non-empty string
  "year": 1965,               // optional integer
  "isbn": "978-0441172719"    // optional string
}
```

Validation rules:

- `title` and `author` are required and must be non-empty strings (400 otherwise).
- `year`, if present, must be an integer (numeric strings are accepted); `null` clears it.
- `isbn`, if present, must be a string; `null` clears it.
- PUT is a full replacement: the body must again contain `title` and `author`.

### Author filter

`GET /books?author=<text>` returns books whose author contains `<text>` as a
case-insensitive substring (LIKE wildcards in the input are matched literally).
Query values are percent-decoded, so `?author=Jane%20Austen` works.

### Examples

```sh
curl http://127.0.0.1:8080/health

curl -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

curl 'http://127.0.0.1:8080/books?author=herbert'
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE http://127.0.0.1:8080/books/1
```

## Tests

`make test` builds `bin/bookapi_tests` and runs 15 tests:

- **Unit tests** (`tests/StoreTests.m`): BookStore CRUD against temporary
  SQLite files — round-tripping, optional fields, validation of required
  title/author, case-insensitive author filtering, update/delete semantics
  (including not-found errors), and persistence across reopens.
- **Integration tests** (`tests/APITests.m`): start the real HTTP server on an
  ephemeral port and exercise every endpoint over the wire — health check,
  create (201 + Location), validation failures (400), listing, `?author=`
  filtering incl. percent-encoded values, get/update/delete, 404/405 handling.

Additionally, `./smoke-test.sh` runs the compiled server binary and exercises
it with `curl` as an end-to-end check.

## Layout

```
src/Book.h/.m          model + JSON dictionary conversion
src/BookStore.h/.m     SQLite storage (prepared statements, thread-safe)
src/HTTPMessage.h/.m   request/response objects, query parsing, percent-decoding
src/HTTPServer.h/.m    BSD-socket HTTP/1.1 server (Connection: close, concurrent)
src/BookAPI.h/.m       routing, validation, JSON error formatting
src/main.m             CLI entry point (--port/--host/--db, signal handling)
tests/                 test harness + unit + integration tests
Makefile               build/run/test targets
smoke-test.sh          curl-based end-to-end smoke test
```

## Design notes / limitations

- One request per connection (`Connection: close`); connections are handled
  concurrently on a global dispatch queue. Chunked transfer-Encoding is not
  supported (Content-Length required for request bodies).
- The SQLite connection is serialized with a lock inside `BookStore`, so the
  store is safe to use from multiple server threads.
- IDs are SQLite `AUTOINCREMENT` rowids and are never reused.