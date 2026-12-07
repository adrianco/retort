# Book API

A REST API service for managing a book collection, written in **Swift** with
**zero external dependencies**: the HTTP server is built directly on POSIX
sockets and Foundation, and data is stored in **SQLite** via the platform's
built-in `SQLite3` module (no third-party packages, nothing to download at
build time).

## Requirements

- macOS with a Swift toolchain (Swift 5.9+; developed and tested on Swift 6.4)
- No package fetching or network access required — `swift build` works
  entirely offline

## Build

```bash
swift build
```

## Run

```bash
swift run BookAPI                       # listens on 0.0.0.0:8080, stores in ./books.db
swift run BookAPI --port 3000           # custom port
swift run BookAPI --host 127.0.0.1      # custom bind address
swift run BookAPI --db /tmp/books.db    # custom database file
swift run BookAPI --db :memory:         # in-memory database (data lost on exit)
```

Or run the compiled binary directly: `.build/debug/BookAPI --help`.

The server prints a line like
`Book API listening on http://localhost:8080 (database: books.db)` on startup
and shuts down gracefully on SIGINT/SIGTERM.

## Endpoints

| Method | Path         | Description                                    | Success |
|--------|--------------|------------------------------------------------|---------|
| GET    | `/health`    | Health check                                   | 200     |
| POST   | `/books`     | Create a book                                  | 201     |
| GET    | `/books`     | List all books (optional `?author=` filter)    | 200     |
| GET    | `/books/{id}`| Get one book                                   | 200     |
| PUT    | `/books/{id}`| Update a book (partial update)                 | 200     |
| DELETE | `/books/{id}`| Delete a book                                  | 204     |

All responses are JSON. Errors are reported as
`{"error": "<message>"}` with the matching status code (400 validation,
404 missing book/route, 405 wrong method, 500 storage failure).

### Book representation

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

`year` and `isbn` are always present in responses (`null` when not set).
`id` is assigned by the server.

### Validation rules

- `title` and `author` are **required** on create and must be non-empty
  strings (surrounding whitespace is trimmed); they are required columns.
- `year` must be an integer (or `null` to omit); `isbn` must be a string
  (or `null`). Booleans and non-integral numbers are rejected.
- Invalid or missing JSON bodies get `400` with an explanatory message.

### Querying and updating

- `GET /books?author=<text>` filters books whose author contains `<text>`
  as a case-insensitive substring (e.g. `?author=tolkien` matches
  "J.R.R. Tolkien"). An empty filter lists everything.
- `PUT /books/{id}` is a **partial update**: only the fields present in the
  JSON body are changed; omitted fields keep their values. An explicit
  `null` for `year`/`isbn` clears that field. Providing no updatable fields
  is a `400`.

### Example session

```bash
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}'

curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=tolkien'
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 -d '{"year":19370}'
curl -X DELETE http://localhost:8080/books/1
curl http://localhost:8080/health
```

## Tests

```bash
swift test
```

31 tests across two suites:

- `BookAPIServerTests` — end-to-end integration tests that start a real HTTP
  server on an ephemeral port against a fresh temporary SQLite database per
  test and exercise every endpoint over the wire: health check, create (with
  validation failures for missing/blank title, missing author, wrong types,
  malformed JSON), listing, case-insensitive author filtering, get by id
  (including 404/400 cases), partial updates, clearing fields with `null`,
  delete, 404/405 routing behaviour, and trailing-slash equivalence.
- `BookRepositoryTests` — unit tests for the SQLite storage layer: id
  assignment, field round-tripping, ordering, author filtering, partial
  update semantics, and delete behaviour.

## Project layout

```
Package.swift
Sources/
  BookAPI/main.swift              # CLI entry point (options, startup, signals)
  BookAPIKit/
    Book.swift                    # Book model + partial-update descriptor
    BookRepository.swift          # SQLite storage (thread-safe, serialized)
    HTTPMessage.swift             # request/response types + HTTP parsing
    HTTPServer.swift              # POSIX-socket HTTP/1.1 server
    Router.swift                  # pattern-matching router ("/books/:id")
    BookRoutes.swift              # endpoint handlers + validation
Tests/
  BookAPITests/
    HTTPTestClient.swift          # minimal socket-based test client
    BookAPIServerTests.swift      # integration tests
    BookRepositoryTests.swift     # repository unit tests
```

## Design notes

- **Threading model:** one accept loop on a background thread; each
  connection is served on its own thread (thread-per-connection), one
  request per connection (`Connection: close`). All SQLite access is
  serialized through a single dispatch queue, so the single database
  connection is safe across threads.
- **Robustness:** `SO_NOSIGPIPE` prevents crashes on closed peers, socket
  timeouts prevent stalled clients from holding threads, header/body size
  limits are enforced, and `LIKE` filter input is wildcard-escaped.
- **Storage:** one `books` table
  (`id INTEGER PRIMARY KEY AUTOINCREMENT, title, author, year, isbn`),
  created automatically on first use.