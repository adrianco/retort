# Book Collection REST API (C++)

A small REST API service for managing a book collection, written in C++17 with
no dependencies beyond SQLite and the C++ standard library. It includes a
minimal threaded HTTP/1.1 server, a hand-rolled JSON parser/serializer, and a
SQLite-backed storage layer.

## Requirements

- C++17 compiler (clang++ / g++)
- CMake >= 3.16
- SQLite3 development files
  - macOS (Homebrew): `brew install sqlite3`
  - Debian/Ubuntu: `apt install libsqlite3-dev`
  - (On macOS the system SDK also provides SQLite, so this often works out of
    the box.)

## Build

```sh
cmake -S . -B build
cmake --build build
```

The server binary is `build/book-api`.

## Run

```sh
./build/book-api                 # listens on :8080, stores data in ./books.db
./build/book-api 9090            # custom port (or PORT env var)
./build/book-api 9090 /tmp/b.db  # custom port and database file (or DB_PATH env var)
```

Configuration precedence: CLI args > environment (`PORT`, `DB_PATH`) > defaults.
Press Ctrl-C to shut down cleanly.

## Endpoints

| Method | Path         | Description                              | Success |
|--------|--------------|------------------------------------------|---------|
| GET    | `/health`    | Health check                             | 200 `{"status":"ok"}` |
| POST   | `/books`     | Create a book                            | 201 + `Location` header |
| GET    | `/books`     | List books (`?author=` filter supported) | 200 JSON array |
| GET    | `/books/{id}`| Get one book                             | 200 |
| PUT    | `/books/{id}`| Replace a book                           | 200 |
| DELETE | `/books/{id}`| Delete a book                            | 204 |

Error responses are JSON: `{"error": "<message>"}` with status 400 (bad
input), 404 (unknown book/route), or 405 (wrong method).

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`year` and `isbn` are optional; they are omitted from responses when not set.

### Validation rules

- `title` and `author` are **required** and must be non-empty strings
  (leading/trailing whitespace is trimmed).
- `year`, if present, must be an integer.
- `isbn`, if present, must be a non-empty string.
- `PUT` is a full replacement: fields omitted from the body (including an
  explicit `null`) are cleared.
- Violations return `400` with a descriptive `error` message.

### Author filter

`GET /books?author=...` matches authors case-insensitively:

```sh
curl 'http://localhost:8080/books?author=Frank%20Herbert'
```

## Examples

```sh
# Health check
curl -i http://localhost:8080/health

# Create
curl -i -X POST http://localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List (with filter)
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=Frank Herbert'

# Read / update / delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 -d '{"title":"Dune","author":"F. Herbert"}'
curl -i -X DELETE http://localhost:8080/books/1
```

## Tests

```sh
ctest --test-dir build --output-on-failure
```

Three test binaries run under CTest:

- `test_json` — unit tests for the JSON parser/serializer (scalars, escapes,
  nesting, invalid input, round-tripping).
- `test_book_store` — unit tests for the SQLite layer (CRUD, validation,
  filtering, update semantics, delete, persistence across reopen).
- `test_http_api` — end-to-end integration tests: starts the real HTTP server
  on an ephemeral port with an in-memory database and drives every endpoint
  over raw sockets (status codes, headers, bodies, filters, error cases).

## Layout

```
src/
  json.h/.cpp        minimal JSON value, parser, serializer
  http_server.h/.cpp threaded HTTP/1.1 server (POSIX sockets), routing
  book_store.h/.cpp  SQLite persistence + book validation
  book_api.h/.cpp    route handlers (books CRUD + health)
  main.cpp           entry point / configuration
tests/
  test_util.h        tiny assertion helpers
  test_json.cpp
  test_book_store.cpp
  test_http_api.cpp
```

## Notes

- The HTTP server is intentionally minimal: HTTP/1.1 with `Connection: close`,
  `Content-Length` bodies (max 1 MB), and one thread per connection. It is
  suitable for local use and testing, not as a production-grade server.
- SQLite accesses are serialized behind a mutex, so the server is safe for
  concurrent requests.