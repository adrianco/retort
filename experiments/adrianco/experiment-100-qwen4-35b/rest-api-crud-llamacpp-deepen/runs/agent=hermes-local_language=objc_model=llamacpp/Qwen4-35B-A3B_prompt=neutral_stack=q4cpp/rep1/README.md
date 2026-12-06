# book-api

A REST API service for managing a book collection, written in Objective-C
with no third-party dependencies. It uses Foundation for JSON/HTTP plumbing,
libsqlite3 (bundled with macOS) for storage, and a small built-in HTTP/1.1
server on BSD sockets.

## Requirements

- macOS with Xcode command-line tools (`clang`, Foundation, libsqlite3).
  No Homebrew packages or external frameworks needed.

## Build

```sh
make            # builds build/book-api
make test       # builds and runs the test suite (13 tests)
```

## Run

```sh
make run                                  # listens on 127.0.0.1:8080, db books.db
./build/book-api --port 9000 --db /tmp/mybooks.db
```

Configuration (flags take precedence over environment variables):

| Setting | Flag        | Env variable   | Default    |
|---------|-------------|----------------|------------|
| Port    | `--port N`  | `BOOK_API_PORT`| `8080`     |
| Database| `--db PATH` | `BOOK_API_DB`  | `books.db` |

The server binds to loopback (127.0.0.1) only. Stop it with Ctrl-C.

## Endpoints

All responses are JSON.

| Method | Path         | Description                              | Success |
|--------|--------------|------------------------------------------|---------|
| GET    | `/health`    | Health check                             | 200 `{"status":"ok"}` |
| POST   | `/books`     | Create a book                            | 201 + created book (with `id`) |
| GET    | `/books`     | List all books; optional `?author=` filter (case-insensitive substring match) | 200 + array |
| GET    | `/books/{id}`| Fetch one book                           | 200 + book |
| PUT    | `/books/{id}`| Replace a book                           | 200 + updated book |
| DELETE | `/books/{id}`| Delete a book                            | 204, empty body |

Error responses: `400 {"error": "..."}` for validation failures or malformed
JSON, `404 {"error": "..."}` for missing books/routes, `405` when a path
exists but not for that method, `500` for storage failures.

### Book fields

- `title` (string, required, non-empty)
- `author` (string, required, non-empty)
- `year` (integer, optional; accepted as a JSON number or numeric string)
- `isbn` (string, optional; a JSON number is coerced to a string)

`PUT` is a full replacement: omitted optional fields are cleared.

### Examples

```sh
# Health check
curl http://127.0.0.1:8080/health

# Create
curl -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List, optionally filtered by author
curl http://127.0.0.1:8080/books
curl 'http://127.0.0.1:8080/books?author=herbert'

# Fetch / update / delete one book
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune (Reissue)","author":"Frank Herbert","year":1990}'
curl -X DELETE http://127.0.0.1:8080/books/1
```

## Tests

`make test` builds and runs `tests/BookAPITests.m`, which covers:

- **Unit tests (BookStore):** create/fetch, validation of required
  title/author (plus bad `year` rejection), update/delete semantics
  including not-found errors, and the case-insensitive author filter.
- **Integration tests (HTTP):** a real server is started on an ephemeral
  port against a temporary SQLite file, and every endpoint is exercised
  over the wire — health, create (201), validation errors (400), list and
  `?author=` filtering (including URL-encoded values), get-by-id, 404s,
  update, delete (204), unknown routes (404), and wrong-method (405).

The suite exits non-zero if any test fails.

## Project layout

```
src/BookStore.h/.m     SQLite persistence + validation (thread-safe)
src/HTTPServer.h/.m    Minimal HTTP/1.1 server (BSD sockets, routing)
src/BookRouter.h/.m    Endpoint handlers wiring store <-> HTTP
src/main.m             CLI entry point (--port, --db)
tests/BookAPITests.m   Unit + integration test suite
Makefile               build / test / run targets
```

## Design notes

- The HTTP server is deliberately small: one accept thread, sequential
  request handling, `Connection: close` per response. Sufficient for a
  collection-management API and keeps the dependency surface at zero.
- All SQL uses bound parameters; the author filter is a case-insensitive
  `LIKE` substring match.
- `BookStore` serialises access with `@synchronized`, so it is safe to use
  from multiple threads.
- The database schema is created automatically on first use
  (`id INTEGER PRIMARY KEY AUTOINCREMENT, title, author, year, isbn`).