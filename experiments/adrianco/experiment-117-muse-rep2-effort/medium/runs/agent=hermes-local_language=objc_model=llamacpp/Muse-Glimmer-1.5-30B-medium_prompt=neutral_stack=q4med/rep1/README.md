# Book API (Objective-C)

A REST API for managing a book collection, built with Objective-C
(Foundation + raw POSIX sockets) and SQLite via the C API. No
third-party frameworks or dependencies.

## Prerequisites

- macOS with the Xcode Command Line Tools (provides `clang` and Foundation)
- SQLite 3 headers/library, from Homebrew:

```sh
brew install sqlite3
```

The Makefile picks up the Homebrew SQLite prefix automatically when
present and falls back to the system `-lsqlite3` otherwise.

## Build and run

```sh
make            # builds ./book-api
make run        # listens on http://127.0.0.1:8080, database: ./books.db
```

Or run directly:

```sh
./book-api [port] [db-path]   # defaults: 8080, books.db
PORT=9000 BOOKS_DB=/tmp/books.db ./book-api
```

## API

Books are JSON objects: `{"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}`.
`year` and `isbn` are optional (`null` when unset). `title` and `author`
are required and must be non-empty strings; `year` must be an integer.

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check: `{"status":"ok"}` |
| POST | `/books` | Create a book — `201` with the created book, `400` on invalid input |
| GET | `/books` | List all books, ordered by id. `?author=` filters case-insensitively on a substring of the author name |
| GET | `/books/{id}` | Get one book — `404` if unknown |
| PUT | `/books/{id}` | Update a book. Fields present in the body replace stored values; omitted fields keep their stored value; explicit `null` clears `year`/`isbn`. `404` if unknown |
| DELETE | `/books/{id}` | Delete a book — `204` on success, `404` if unknown |

Errors return JSON: `{"error":"..."}` with `400` (validation),
`404` (not found), `405` (method not allowed), or `500` (database failure).

Example:

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
curl 'localhost:8080/books?author=Herbert'
```

## Tests

```sh
make test
```

Runs two suites:

- `Tests/BookAPITests.m` — 20 handler/store assertions against a
  temporary SQLite database (health, CRUD, validation, author filter,
  persistence, 404s).
- `tests/run_integration.sh` — 10 end-to-end checks against the real
  server over HTTP with `curl` on a scratch port/database.

## Layout

- `main.m` — HTTP/1.1 socket server (request parsing, JSON responses)
- `BookAPI.{h,m}` — request routing and input validation (socket-free, unit-testable)
- `BookStore.{h,m}` — SQLite persistence (prepared statements, serialized access)
- `Makefile`
