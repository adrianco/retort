# Book API (Swift)

A REST API for managing a book collection, built with Swift using only the
standard library / Foundation and the system SQLite3 — no third-party
dependencies. HTTP is served over POSIX sockets; routing and persistence are
separate, independently testable components.

## Requirements

- Swift 5.9+ toolchain (verified with Swift 6.4 on macOS)
- SQLite3 headers, which ship with the Xcode / macOS SDK

## Run

    swift run BookAPI

By default the server listens on port 8080 and stores data in `books.db`
in the working directory. Override with environment variables:

    PORT=3000 BOOKS_DB=/tmp/books.db swift run BookAPI

Build a release binary:

    swift build -c release
    ./.build/release/BookAPI

## Test

    swift test

## Endpoints

| Method | Path           | Description                                  |
|--------|----------------|----------------------------------------------|
| GET    | `/health`      | Health check — `{"status":"ok"}`            |
| POST   | `/books`       | Create a book (201). `title` and `author` required. |
| GET    | `/books`       | List all books; optional `?author=` filter (case-insensitive substring) |
| GET    | `/books/{id}`  | Get one book (404 if missing)                |
| PUT    | `/books/{id}`  | Replace a book (400 on validation, 404 if missing) |
| DELETE | `/books/{id}`  | Delete a book (204, 404 if missing)          |

Example:

    curl -X POST localhost:8080/books \
      -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
    curl 'localhost:8080/books?author=herbert'
    curl localhost:8080/health

Book fields: `id` (server-assigned integer), `title` (required, non-empty),
`author` (required, non-empty), `year` (optional integer, 0–9999),
`isbn` (optional string). Errors are JSON: `{"error":"..."}` with a 4xx/5xx
status. Data persists in the SQLite file across restarts.

## Layout

- `Sources/BookAPILib/Book.swift` — models and input validation
- `Sources/BookAPILib/BookStore.swift` — thread-safe SQLite store
- `Sources/BookAPILib/Router.swift` — transport-independent request handling
- `Sources/BookAPILib/HTTPServer.swift` — POSIX-socket HTTP/1.1 server
- `Sources/BookAPI/main.swift` — entry point (`PORT`, `BOOKS_DB` env vars)
- `Tests/BookAPITests/BookAPITests.swift` — integration tests
