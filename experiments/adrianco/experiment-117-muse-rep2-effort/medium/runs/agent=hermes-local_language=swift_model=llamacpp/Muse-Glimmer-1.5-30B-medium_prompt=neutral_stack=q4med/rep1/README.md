# Book API

A REST API for managing a book collection, written in Swift with zero
third-party dependencies. HTTP is served over POSIX sockets (Foundation /
Darwin) and data is stored in SQLite via the system `SQLite3` module.

## Requirements

- Swift 5.9+ toolchain (developed/tested on Swift 6.4, macOS)

## Build & test

    swift build
    swift test

## Run

    swift run BookAPI                  # listens on http://127.0.0.1:8080, DB: ./books.db
    swift run BookAPI 9000             # custom port (argv), or:
    PORT=9000 DB_PATH=/tmp/books.db swift run BookAPI

The database file is created automatically on first run and data persists
across restarts.

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check → `{"status":"ok"}` |
| POST | `/books` | Create a book. `title` and `author` required; `year`, `isbn` optional → `201` |
| GET | `/books` | List all books; `?author=` filters (case-insensitive substring) |
| GET | `/books/{id}` | Get one book → `200`, or `404` |
| PUT | `/books/{id}` | Replace a book (`title`/`author` required) → `200`, `400`, or `404` |
| DELETE | `/books/{id}` | Delete a book → `204`, or `404` |

Invalid JSON, missing/blank `title` or `author`, or an out-of-range `year`
return `400` with `{"error": "..."}`. Unknown routes return `404`.

## Example

    curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
      -d '{"title":"1984","author":"George Orwell","year":1949,"isbn":"9780451524935"}'
    curl 'localhost:8080/books?author=Orwell'
    curl localhost:8080/books/1
    curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
      -d '{"title":"Nineteen Eighty-Four","author":"George Orwell","year":1949}'
    curl -X DELETE localhost:8080/books/1

## Layout

- `Sources/BookAPILib/Book.swift` — model, input validation, error type
- `Sources/BookAPILib/BookStore.swift` — SQLite persistence (serialized access)
- `Sources/BookAPILib/HTTPServer.swift` — HTTP server, router, JSON handling
- `Sources/BookAPI/main.swift` — entry point / configuration
- `Tests/BookAPITests/BookAPITests.swift` — 7 integration tests over real HTTP
  (health, create/get, validation, list + author filter, update, delete/404,
  and on-disk persistence)
