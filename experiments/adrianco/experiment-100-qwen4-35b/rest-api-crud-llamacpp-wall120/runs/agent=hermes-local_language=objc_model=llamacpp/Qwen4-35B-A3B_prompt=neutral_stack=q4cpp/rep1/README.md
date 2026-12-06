# Book API — Objective-C REST Service

A REST API for managing a book collection, written in pure Objective-C.
It has **no external dependencies**: the HTTP server is built directly on
BSD sockets + GCD, and persistence uses SQLite via the `sqlite3` C API
(shipped with macOS). JSON is handled with `NSJSONSerialization`.

## Requirements

- macOS with Xcode (or the Command Line Tools) installed — provides
  `clang`, the macOS SDK, Foundation, and the system `libsqlite3`.
- No package manager or network access needed.

## Build

```sh
make            # builds ./book-api-server
```

## Run

```sh
./book-api-server                       # listens on 127.0.0.1:8080, db: books.db
./book-api-server --port 9090           # custom port (0 picks a free port)
./book-api-server --db /tmp/books.db    # custom SQLite database file
./book-api-server --host 0.0.0.0        # bind a non-loopback interface
```

Stop with Ctrl-C. The database file is created on first use.

## Test

```sh
make test       # builds and runs the XCTest suite via `xcrun xctest`
```

The suite has 14 tests in three layers:

- `BookStoreTests` — unit tests for the SQLite layer (CRUD, optional
  fields, case-insensitive author filter, persistence across reopens).
- `BookAPITests` — unit tests for the router: validation rules, status
  codes, Location headers, full in-process CRUD flow.
- `BookAPIHTTPIntegrationTests` — end-to-end tests that start a real
  server on an ephemeral port and drive it over HTTP with `NSURLSession`.

## API

All responses are JSON. Errors are `{"error": "<message>"}`.

| Method | Path        | Description                                    | Success |
|--------|-------------|------------------------------------------------|---------|
| GET    | `/health`   | Health check                                   | 200 `{"status":"ok"}` |
| GET    | `/books`    | List all books; optional `?author=` filter     | 200 array |
| POST   | `/books`    | Create a book                                  | 201 + `Location: /books/{id}` |
| GET    | `/books/{id}` | Fetch one book                               | 200 |
| PUT    | `/books/{id}` | Replace a book (full update)                 | 200 |
| DELETE | `/books/{id}` | Delete a book                                 | 204 |
| —      | anything else |                                              | 404 / 405 |

Book fields:

| Field  | Type    | Required | Notes                                  |
|--------|---------|----------|----------------------------------------|
| title  | string  | yes      | non-empty after trimming whitespace    |
| author | string  | yes      | non-empty after trimming whitespace    |
| year   | integer | no       | also accepts a numeric string          |
| isbn   | string  | no       |                                        |

Notes:

- `?author=` filtering is an **exact, case-insensitive** match
  (`?author=frank%20herbert` matches "Frank Herbert" but not
  "Frank Herbertson"). An empty or missing `author` returns all books.
- `PUT` replaces the whole resource: fields omitted from the body are
  cleared. `title` and `author` remain required.
- Unknown paths return 404; known paths with an unsupported method
  return 405 with an `Allow` header; non-numeric ids return 400.

### Example session

```sh
curl -i http://127.0.0.1:8080/health

curl -i -X POST http://127.0.0.1:8080/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

curl -i http://127.0.0.1:8080/books
curl -i 'http://127.0.0.1:8080/books?author=Frank%20Herbert'
curl -i http://127.0.0.1:8080/books/1

curl -i -X PUT http://127.0.0.1:8080/books/1 \
     -H 'Content-Type: application/json' \
     -d '{"title":"Dune (Reissue)","author":"Frank Herbert","year":1965}'

curl -i -X DELETE http://127.0.0.1:8080/books/1
```

## Project layout

```
Sources/
  Book.h/m          Model + JSON dictionary conversion
  BookStore.h/m     SQLite persistence (serialized via dispatch queue)
  HTTPServer.h/m    Minimal HTTP/1.1 server: BSD sockets, keep-alive,
                    {placeholder} route templates, query parsing
  BookAPI.h/m       Router: maps requests to store operations, validation
  main.m            CLI entry point (--port/--host/--db)
Tests/
  BookAPITests.m    XCTest suite (store, router, end-to-end HTTP)
Makefile            build / test / run / clean
```

## Design notes

- **Layering.** `BookAPI` knows nothing about sockets and `HTTPServer`
  knows nothing about books, so the router can be unit-tested by calling
  `handleMethod:path:query:body:` directly while integration tests
  exercise the real network stack.
- **Thread safety.** Each connection is handled on a GCD worker thread;
  all SQLite access is serialized through a dedicated serial queue on a
  single `SQLITE_OPEN_FULLMUTEX` connection, so concurrent requests are
  safe.
- **HTTP subset.** The server implements what a JSON REST API needs:
  request-line/header parsing, `Content-Length` bodies, keep-alive,
  percent-decoded query strings, and correct status lines. It is not a
  general-purpose web server (no chunked encoding, TLS, or static files).
