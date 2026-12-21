# Book API (C)

A REST API for managing a book collection, written in C. It uses only the
POSIX socket API and the SQLite C library — no web framework — and stores
books in an embedded SQLite database.

## Endpoints

| Method | Path          | Description                                     |
|--------|---------------|-------------------------------------------------|
| GET    | `/health`     | Health check — `{"status":"ok"}`                |
| POST   | `/books`      | Create a book (JSON: `title`, `author`, `year`, `isbn`) |
| GET    | `/books`      | List all books; optional `?author=` filter      |
| GET    | `/books/{id}` | Get a single book                               |
| PUT    | `/books/{id}` | Replace a book (full update)                    |
| DELETE | `/books/{id}` | Delete a book (204 No Content)                  |

`title` and `author` are required, non-empty strings. `year` (integer) and
`isbn` (string) are optional. Validation failures return `400` with a JSON
`{"error": "..."}` body; missing books return `404`; unknown methods return
`405`.

Example:

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Frank%20Herbert'
```

## Requirements

- A C compiler (clang or gcc)
- SQLite development headers/library (on macOS: `brew install sqlite3`)

## Build and run

```sh
make            # builds ./book_api
make run        # runs on http://localhost:8080, DB at ./books.db
```

Configuration via environment variables:

- `PORT` — listen port (default `8080`)
- `BOOKS_DB` — SQLite file path (default `books.db`)

## Tests

```sh
make test       # builds, then runs test_api.py against a throwaway DB/port
```

`test_api.py` is an integration test that starts the real server and covers
health, CRUD, author filtering, validation, and 404/405 handling.

## Files

- `book_api.c` — server, JSON handling, and SQLite access
- `Makefile` — build / test / run
- `test_api.py` — integration tests
