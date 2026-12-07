# Book API (Objective-C)

A REST API service for managing a book collection, written in Objective-C
with no third-party dependencies. It uses Foundation for JSON, libsqlite3
for storage, and a small BSD-sockets HTTP/1.1 server.

## Requirements

- macOS with Xcode command line tools (`clang`)
- libsqlite3 (ships with macOS)

No package managers or external libraries needed.

## Build

```sh
make          # builds bin/book-api and bin/run-tests
```

## Run

```sh
./bin/book-api                # port 8080, database ./books.db
./bin/book-api 9090           # custom port
./bin/book-api 9090 /tmp/books.db   # custom port + database path
```

Environment variables `BOOK_API_PORT` and `BOOK_API_DB` are also honored
(command-line arguments take precedence). The server binds to 127.0.0.1
and shuts down cleanly on SIGINT/SIGTERM (Ctrl-C).

## Test

```sh
make test
```

Runs the suite in `tests/RunTests.m`: unit tests for the SQLite store and
the API router (no network), plus an integration test that boots a real
HTTP server on an ephemeral port and exercises the full REST flow over TCP.
Exit code 0 means all checks passed.

## Endpoints

| Method | Path         | Description                                | Success |
|--------|--------------|--------------------------------------------|---------|
| GET    | `/health`    | Health check                                | 200 `{"status":"ok"}` |
| POST   | `/books`     | Create a book                               | 201 + `Location` header |
| GET    | `/books`     | List all books (`?author=` filter)          | 200 `{"books":[...]}` |
| GET    | `/books/{id}`| Get one book                                | 200 |
| PUT    | `/books/{id}`| Update a book (partial update allowed)      | 200 |
| DELETE | `/books/{id}`| Delete a book                               | 204 |

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`title` and `author` are required (non-empty strings). `year` (integer)
and `isbn` (string) are optional. On PUT you may send any subset of those
four fields; unknown fields are rejected.

### Error responses

All errors are JSON: `{"error": "<message>"}` with status 400 (validation /
bad input), 404 (not found), or 405 (method not allowed, with an `Allow`
header).

### Examples

```sh
curl -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'

curl 'http://127.0.0.1:8080/books?author=Frank%20Herbert'
curl -X PUT http://127.0.0.1:8080/books/1 -H 'Content-Type: application/json' -d '{"year":1966}'
curl -X DELETE http://127.0.0.1:8080/books/1
curl http://127.0.0.1:8080/health
```

## Layout

```
src/HTTPServer.h/.m   BSD-sockets HTTP/1.1 server + request/response types
src/BookStore.h/.m    SQLite-backed, thread-safe book storage
src/BookAPI.h/.m      Request routing, validation, JSON responses
src/main.m            Server entry point
tests/RunTests.m      Unit + integration test suite
Makefile              build / test / run / clean
```

## Design notes

- The HTTP server is deliberately minimal: one thread per connection,
  `Connection: close`, Content-Length framing. Enough for a clean REST
  service without pulling in a framework.
- `BookAPI` implements the `APIHandler` protocol and is pure logic over
  `HTTPRequest`/`HTTPResponse`, so it is unit-testable without sockets.
- `BookStore` serializes access with an `NSLock`, making it safe to share
  across the server's connection threads; it also supports `:memory:`
  databases for tests.
- The author filter is case-insensitive (`COLLATE NOCASE`) and query
  parameters are percent-decoded (including `+` as space).