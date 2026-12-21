# Book Collection REST API (C)

A small REST API for managing a book collection, written in C on plain
POSIX sockets with SQLite for storage. No third-party C libraries beyond
SQLite3 — the JSON parser and HTTP server are included in the source.

## Requirements

- A C compiler (`cc` / `clang`) and `make`
- SQLite3 development headers and library (e.g. `brew install sqlite`
  on macOS, `apt install libsqlite3-dev` on Debian/Ubuntu). The
  `Makefile` uses `pkg-config --cflags --libs sqlite3` when available
  and falls back to `-lsqlite3`.

## Build

    make

This produces the `book-api` executable.

## Run

    ./book-api

Defaults: listen on port `8080`, database file `books.db` in the
current directory.

Override with environment variables (or command-line arguments):

    PORT=3000 DB_PATH=./books.db ./book-api
    ./book-api 3000 ./books.db

## API

All responses are JSON (except `204 No Content`).

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check — `{"status":"ok"}` |
| POST | `/books` | Create a book. `title` and `author` are required (non-empty strings); `year` (integer) and `isbn` (string) are optional. Returns `201` with the created book, or `400` on validation errors. |
| GET | `/books` | List all books, ordered by id. Optional `?author=` filter (case-insensitive substring match). |
| GET | `/books/{id}` | Get one book, or `404`. |
| PUT | `/books/{id}` | Update a book. Fields present in the body are validated and overwritten; omitted `year`/`isbn` are left unchanged. Returns `200`, `404`, or `400`. |
| DELETE | `/books/{id}` | Delete a book. Returns `204`, or `404` if it does not exist. |

Example:

    curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:8080/books?author=Herbert'
    curl localhost:8080/books/1
    curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
    curl -X DELETE localhost:8080/books/1
    curl localhost:8080/health

## Tests

Integration tests start the real server on a free port with a temporary
SQLite database and exercise every endpoint over HTTP (health, CRUD,
validation, author filter, persistence across restart, 404/405 handling):

    make test

## Layout

- `server.c` — HTTP server and route handlers
- `db.c` / `db.h` — SQLite storage layer
- `json.c` / `json.h` — minimal JSON object parser and string escaping
- `tests/test_api.py` — integration tests
