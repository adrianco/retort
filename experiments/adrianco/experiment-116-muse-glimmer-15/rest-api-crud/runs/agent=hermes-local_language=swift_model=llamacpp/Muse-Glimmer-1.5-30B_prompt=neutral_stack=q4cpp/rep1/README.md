# Book API

A REST API for managing a book collection, written in Swift with zero
third-party dependencies: a raw POSIX-socket HTTP server and the system
SQLite3 library (`import SQLite3`).

## Requirements

- Swift 5.9+ toolchain (developed against Swift 6.4 on macOS; the package
  uses `tools-version: 5.9` so it also builds with older toolchains).
- macOS or Linux with the SQLite3 SDK headers/module available.

## Run

```sh
swift run BookAPI
# Listening on http://127.0.0.1:8080 (db: books.db)
```

Configuration via environment variables:

| Variable   | Default     | Description               |
|------------|-------------|---------------------------|
| `PORT`     | `8080`      | HTTP listen port          |
| `HOST`     | `127.0.0.1` | Bind address              |
| `BOOKS_DB` | `books.db`  | SQLite database file path |

Build a standalone binary with `swift build -c release` (`.build/release/BookAPI`).

## Test

```sh
swift test
```

## API

All responses are JSON. `title` and `author` are required (non-empty);
`year` and `isbn` are optional and returned as `null` when unset. Invalid
input returns `400` with an `{"error": ...}` body; unknown IDs return `404`.

| Method | Path           | Description                                      |
|--------|----------------|--------------------------------------------------|
| GET    | `/health`      | Health check — `{"status": "ok"}`               |
| POST   | `/books`       | Create a book — `201` with the created book     |
| GET    | `/books`       | List books; optional `?author=` filter (case-insensitive substring) |
| GET    | `/books/{id}`  | Get one book                                     |
| PUT    | `/books/{id}`  | Replace a book — `200`                           |
| DELETE | `/books/{id}`  | Delete a book — `204`                            |

Example:

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Herbert'
```

## Layout

- `Sources/BookAPILib/Book.swift` — model, input decoding, validation
- `Sources/BookAPILib/BookStore.swift` — thread-safe SQLite store
- `Sources/BookAPILib/Router.swift` — request routing / status codes (testable without sockets)
- `Sources/BookAPILib/HTTPServer.swift` — socket server
- `Sources/BookAPI/main.swift` — entry point
- `Tests/BookAPITests/BookAPITests.swift` — router, store, and live-HTTP tests
