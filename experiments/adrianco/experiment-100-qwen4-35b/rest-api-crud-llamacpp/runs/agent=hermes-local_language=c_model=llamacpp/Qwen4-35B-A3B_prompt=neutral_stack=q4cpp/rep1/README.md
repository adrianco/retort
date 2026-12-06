# Book Collection REST API

A REST API service for managing a book collection, written in plain **C**
(C11, POSIX sockets + pthreads) with **SQLite** for storage. No third-party
dependencies beyond `libsqlite3`, which ships with macOS and most Linux
distributions.

## Features

- JSON REST API for books (create / list / get / update / delete)
- `?author=` filter on the list endpoint (case-insensitive)
- Input validation: `title` and `author` are required, non-blank strings;
  `year` must be an integer; `isbn` must be a string
- Appropriate HTTP status codes (200 / 201 / 204 / 400 / 404 / 405)
- Health check endpoint
- Threaded server (one thread per connection), SQLite access serialised
  behind a mutex
- Unit + integration test suite (173 assertions, no external test framework)

## Layout

```
src/json.[ch]          minimal JSON parser + builder
src/db.[ch]            SQLite persistence layer (schema, CRUD)
src/http_server.[ch]   minimal threaded HTTP/1.1 server
src/app.[ch]           routing, validation, JSON encoding (HTTP-agnostic)
src/main.c             entry point
tests/                 test harness + unit/integration tests
Makefile
```

## Build

Requirements: a C11 compiler (clang or gcc), `make`, and the SQLite3
development library.

```sh
# macOS: libsqlite3 is part of the system/SDK — nothing extra needed.
# Debian/Ubuntu, if headers are missing:
#   sudo apt install libsqlite3-dev

make          # builds ./book-api
make test     # builds and runs the test suite
make clean
```

## Run

```sh
./book-api [--port N] [--db PATH]
```

- `--port` — TCP port to listen on (default `8080`)
- `--db` — SQLite database file (default `books.db`; created on first run)

The server binds to `127.0.0.1`. Shut down with Ctrl-C / SIGTERM.

## Endpoints

| Method | Path        | Description                              | Success |
|--------|-------------|------------------------------------------|---------|
| GET    | `/health`   | Health check                             | 200     |
| POST   | `/books`    | Create a book                            | 201     |
| GET    | `/books`    | List books (`?author=` filter supported) | 200     |
| GET    | `/books/{id}` | Get one book                          | 200     |
| PUT    | `/books/{id}` | Replace a book (full update)           | 200     |
| DELETE | `/books/{id}` | Delete a book                          | 204     |

Book JSON shape:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013549"}
```

`year` and `isbn` are optional on input; they are returned as `null` when
absent. `PUT` is a full replacement: fields omitted from the body are
cleared (set to `null`).

### Examples

```sh
# Health
curl http://127.0.0.1:8080/health
# {"status":"ok"}

# Create
curl -X POST http://127.0.0.1:8080/books \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013549"}'
# 201 {"id":1,"title":"Dune",...}

# Validation error (author missing)
curl -X POST http://127.0.0.1:8080/books -d '{"title":"No Author"}'
# 400 {"error":"author is required and must be a string"}

# List, with author filter (URL-encoded, case-insensitive)
curl "http://127.0.0.1:8080/books?author=frank%20herbert"

# Get / update / delete
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 -d '{"title":"Dune","author":"Frank Herbert"}'
curl -X DELETE http://127.0.0.1:8080/books/1   # 204, empty body
```

Errors are returned as `{"error": "<message>"}` with 400 (validation),
404 (not found), or 405 (method not allowed).

## Tests

`make test` builds `build/run_tests` and runs four suites:

- **JSON** — parser (objects, arrays, escapes, surrogate pairs, strict
  numbers, error cases) and builder round-trips/escaping
- **DB** — CRUD against SQLite, author filtering, update-clears-optional
  semantics, persistence across database reopen
- **App** — routing, status codes, and validation driven through
  `app_handle()` directly
- **HTTP** — end-to-end integration over real sockets: a full CRUD
  lifecycle, filter, validation errors, and repeated requests through the
  threaded server

The suite prints one summary line (`N checks, 0 failed`) and exits non-zero
on any failure.