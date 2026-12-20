# Book API (Objective-C)

REST API for managing a book collection, built with Foundation + POSIX
sockets and SQLite3 — no third-party dependencies (macOS, Xcode toolchain).

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check → `{"status":"ok"}` |
| POST | `/books` | Create a book (`title`, `author` required; `year`, `isbn` optional) → 201 |
| GET | `/books` | List all books; optional `?author=` filter (case-insensitive substring) |
| GET | `/books/{id}` | Get one book → 404 if missing |
| PUT | `/books/{id}` | Replace a book (`title`, `author` required) → 404 if missing |
| DELETE | `/books/{id}` | Delete a book → 204 → 404 if missing |

Invalid JSON, missing/empty `title` or `author`, or a non-integer `year`
return `400 {"error": "..."}`. Unknown routes return 404, unsupported
methods on known routes return 405.

Example:

    curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:8080/books?author=herbert'

## Setup & run

Requires macOS with the Xcode Command Line Tools (`clang`, `xcrun`).

    make          # build BookAPI and BookAPITests
    make run      # serve on http://127.0.0.1:8080, data in ./books.db
    make test     # run unit + HTTP integration tests
    make clean

Configuration via environment variables:

- `PORT` — listen port (default `8080`)
- `BOOKS_DB` — SQLite file path (default `books.db`)

## Layout

- `BookStore.{h,m}` — SQLite persistence and input validation
- `BookServer.{h,m}` — HTTP/1.1 server and routing
- `main.m` — entry point
- `Tests.m` — store unit tests plus live-server HTTP integration tests
  (raw-socket client, temp databases, ephemeral port 18099)
