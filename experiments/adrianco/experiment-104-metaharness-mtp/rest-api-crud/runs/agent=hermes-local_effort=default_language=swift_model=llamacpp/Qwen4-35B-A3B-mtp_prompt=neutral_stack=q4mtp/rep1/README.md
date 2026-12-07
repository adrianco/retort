# BookAPI

A REST API service for managing a book collection, written in Swift with
zero external dependencies. The HTTP layer is a small HTTP/1.1 server built
directly on POSIX sockets, and storage is SQLite via the macOS SDK's
`SQLite3` module — so the only requirement is a Swift toolchain.

## Requirements

- macOS with the Xcode (or Command Line Tools) Swift toolchain, Swift 5.9+
- No package downloads, no external services — `swift build` works offline

## Build

```sh
swift build
```

## Run

```sh
swift run BookAPI                       # listens on 127.0.0.1:8080, database books.db
swift run BookAPI --port 3000           # different port
swift run BookAPI --port 0              # let the OS pick a free port (prints the chosen port)
swift run BookAPI --host 0.0.0.0        # bind all interfaces
swift run BookAPI --db /path/to/data.db # different SQLite file
```

Or run the built binary directly: `.build/debug/BookAPI --help`.

Stop the server with Ctrl-C (SIGINT/SIGTERM are handled for graceful shutdown).

## Test

```sh
swift test
```

The suite contains 36 tests across three layers:

- `BookRepositoryTests` — unit tests for the SQLite storage layer
  (CRUD, id sequencing, author filtering with LIKE-wildcard escaping,
  partial updates)
- `HTTPParserTests` — unit tests for the incremental request parser,
  percent-decoding and query-string handling
- `BookAPIServerTests` — end-to-end integration tests that start a real
  server on an ephemeral port over real sockets against a temporary SQLite
  database, and exercise every endpoint, status code, and validation rule

## API

All responses are JSON (`Content-Type: application/json`). Errors are
`{"error": "<message>"}`.

| Method | Path         | Description                                    | Success |
|--------|--------------|------------------------------------------------|---------|
| GET    | `/health`    | Health check                                   | 200 `{"status":"ok"}` |
| POST   | `/books`     | Create a book                                  | 201 + `Location: /books/{id}` |
| GET    | `/books`     | List books, optional `?author=` filter         | 200 JSON array |
| GET    | `/books/{id}`| Get one book                                   | 200 |
| PUT    | `/books/{id}`| Update a book (partial)                        | 200 |
| DELETE | `/books/{id}`| Delete a book                                  | 204, no body |

Unknown paths return 404; known paths with the wrong method return 405 with
an `Allow` header.

### Book representation

```json
{
  "id": 1,
  "title": "The Left Hand of Darkness",
  "author": "Ursula K. Le Guin",
  "year": 1969,
  "isbn": "978-0441478125"
}
```

`year` and `isbn` are optional; when unset the keys are omitted from
responses rather than emitted as `null`.

### Examples

```sh
# Create
curl -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Neuromancer","author":"William Gibson","year":1984,"isbn":"978-0441569564"}'

# List all / filter by author (case-insensitive substring match)
curl http://127.0.0.1:8080/books
curl "http://127.0.0.1:8080/books?author=gibson"

# Get one
curl http://127.0.0.1:8080/books/1

# Update (only the fields you send are changed)
curl -X PUT http://127.0.0.1:8080/books/1 -d '{"year":1985}'

# Clear an optional field
curl -X PUT http://127.0.0.1:8080/books/1 -d '{"isbn":null}'

# Delete
curl -X DELETE http://127.0.0.1:8080/books/1
```

### Validation rules

- `title` and `author` are required on create: they must be present, be
  strings, and not be empty or whitespace-only. Missing/invalid → 400 with a
  message naming the problem (e.g. `{"error":"title is required"}`).
- `year`, if present, must be an integer (booleans and fractional numbers
  are rejected); `null` clears it.
- `isbn`, if present, must be a string or `null`.
- PUT bodies are partial: absent fields are left unchanged; `title`/`author`
  may not be set to `null` (they are required columns), but `year`/`isbn`
  can be cleared with `null`.
- Unknown fields in the body are ignored.

### Notes on behaviour

- The server speaks HTTP/1.1 with one request per connection
  (`Connection: close`), which keeps the implementation small and is fully
  compatible with curl and standard HTTP clients.
- `GET /books?author=` filtering is a case-insensitive substring match;
  SQL `LIKE` wildcards (`%`, `_`) in the filter value are treated literally.
- IDs are auto-incrementing integers starting at 1.
- Data lives in a single SQLite file (default `books.db` in the working
  directory); the schema is created automatically on first run.

## Project layout

```
Package.swift
Sources/
  BookAPIKit/            # reusable library
    Book.swift           # Book model, update-field types, JSON conversion
    HTTPMessage.swift    # request/response types, incremental parser, URI helpers
    HTTPServer.swift     # POSIX-socket HTTP/1.1 server (thread-per-connection)
    Router.swift         # pattern-based router with path params + 404/405
    BookRepository.swift # SQLite storage (serial dispatch queue = thread-safe)
    BookRoutes.swift     # endpoint handlers, body parsing, validation
  BookAPI/
    main.swift           # CLI entry point: flags, signal handling, startup
Tests/
  BookAPITests/
    HTTPTestClient.swift # raw-socket HTTP client used by integration tests
    BookRepositoryTests.swift
    HTTPParserTests.swift
    BookAPIServerTests.swift
```

## Design notes

- **No dependencies.** The task allows any language-equivalent embedded DB;
  on macOS the `SQLite3` C library ships with the SDK, so
  `import SQLite3` works in a plain SwiftPM target with no system-library
  target or package fetching.
- **Thread safety.** The HTTP server handles each connection on its own
  thread; `BookRepository` funnels all SQLite access through a serial
  dispatch queue around a single connection, so handlers need no locks.
- **Toolchain note.** The package uses `swift-tools-version:5.9`, which
  builds in Swift 5 language mode; this avoids Swift 6 strict-concurrency
  friction around the socket/thread code without changing any behaviour.