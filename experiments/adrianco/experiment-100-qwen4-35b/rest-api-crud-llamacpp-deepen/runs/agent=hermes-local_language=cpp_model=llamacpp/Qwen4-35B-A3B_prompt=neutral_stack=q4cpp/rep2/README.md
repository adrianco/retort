# Book API — C++ REST Service

A REST API for managing a book collection, written in modern C++ (C++17).
Data is stored in SQLite; all requests and responses are JSON.

## Features

- `POST /books` — create a book (`title`, `author`, `year`, `isbn`)
- `GET /books` — list all books, with optional `?author=` filter
- `GET /books/{id}` — fetch a single book
- `PUT /books/{id}` — replace a book
- `DELETE /books/{id}` — delete a book
- `GET /health` — health check
- Input validation (`title` and `author` are required, non-empty strings)
- JSON error bodies with appropriate HTTP status codes
- Thread-safe SQLite storage (mutex-guarded, works with the server's
  thread-per-connection model)

## Requirements

- CMake >= 3.16
- A C++17 compiler (Apple Clang / Clang / GCC)
- SQLite3 development files (e.g. `brew install sqlite` on macOS)

All other dependencies are vendored under `third_party/` (no network access
needed at build time):

| Library    | Version | Use                          | License |
|------------|---------|------------------------------|---------|
| cpp-httplib| 0.70.0  | HTTP server/client           | MIT     |
| cJSON      | 1.7.19  | JSON parsing/serialization   | MIT     |

## Build

```sh
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
```

This produces:

- `build/bookserver` — the API server
- `build/bookapi_tests` — the test suite

## Run

```sh
./build/bookserver                       # listens on 0.0.0.0:8080, db: books.db
./build/bookserver --port 3000 --db /tmp/books.db
./build/bookserver --help
```

Options (CLI flags override environment variables):

| Flag | Env var | Default | Meaning |
|------|---------|---------|---------|
| `-p, --port` | `BOOKS_PORT` | `8080` | port to listen on |
| `-a, --host` | — | `0.0.0.0` | address to bind |
| `-d, --db` | `BOOKS_DB` | `books.db` | SQLite database file |

The database file (and its schema) is created on first run.

## API

All responses are `application/json`. Errors use the shape `{"error": "..."}`.

### Book object

```json
{
  "id": 1,
  "title": "The Pragmatic Programmer",
  "author": "Andrew Hunt",
  "year": 1999,
  "isbn": "978-0201616224"
}
```

`year` and `isbn` are optional and serialize as `null` when absent.

### Endpoints

| Method | Path | Success | Notes |
|--------|------|---------|-------|
| GET | `/health` | `200 {"status":"ok"}` | `503` if the database is unusable |
| POST | `/books` | `201` + `Location: /books/{id}` + book JSON | `400` on invalid input |
| GET | `/books` | `200` + JSON array of books, ordered by id | optional `?author=` filter |
| GET | `/books/{id}` | `200` + book JSON | `404` unknown id, `400` non-numeric id |
| PUT | `/books/{id}` | `200` + updated book JSON | `400` invalid input, `404` unknown id |
| DELETE | `/books/{id}` | `204` (no body) | `404` unknown id |

### Validation rules

- `title` — **required**, must be a non-empty string (whitespace is trimmed).
- `author` — **required**, must be a non-empty string (whitespace is trimmed).
- `year` — optional; must be an integer (strings and floats are rejected).
- `isbn` — optional; must be a string.
- The body must be a JSON object; unknown fields are ignored.
- `PUT` uses full-replacement semantics: send the complete representation.
  Omitted (or `null`) `year`/`isbn` are cleared, matching what `GET` returns.

### Author filter

`GET /books?author=<name>` returns books whose author matches the value
exactly, case-insensitively. An empty value (`?author=`) or a missing
parameter lists all books. Percent-encode spaces, e.g. `?author=Alan%20Turing`.

### Examples

```sh
# Health check
curl http://localhost:8080/health
# {"status":"ok"}

# Create a book
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Pragmatic Programmer","author":"Andrew Hunt","year":1999,"isbn":"978-0201616224"}'
# HTTP 201, Location: /books/1
# {"id":1,"title":"The Pragmatic Programmer","author":"Andrew Hunt","year":1999,"isbn":"978-0201616224"}

# List / filter
curl http://localhost:8080/books
curl "http://localhost:8080/books?author=Andrew%20Hunt"

# Fetch one
curl http://localhost:8080/books/1

# Update (full replacement)
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Pragmatic Programmer, 20th Anniversary","author":"Andrew Hunt and David Thomas","year":2019}'

# Delete
curl -i -X DELETE http://localhost:8080/books/1
# HTTP/1.1 204 No Content

# Errors
curl -X POST http://localhost:8080/books -d '{"author":"Nobody"}'
# HTTP 400 {"error":"title is required"}
curl http://localhost:8080/books/999
# HTTP 404 {"error":"book not found"}
```

## Tests

```sh
ctest --test-dir build --output-on-failure
# or run the binary directly:
./build/bookapi_tests
```

The suite (12 test cases, 200+ assertions) covers:

- **Unit** — the SQLite storage layer (CRUD, filtering, NULL handling) and
  the JSON parse/serialize layer (validation rules, trimming, round-trips),
  exercised directly without HTTP.
- **Integration** — the full HTTP stack: each test starts a real server on an
  ephemeral localhost port backed by a temporary SQLite file and drives it
  through a real HTTP client. Covers health, create (with and without
  optional fields), input validation (12 invalid payloads), listing and the
  author filter (exact, case-insensitive, empty, unknown), get/update/delete
  including 404/400 paths, JSON 404s for unknown routes, and database
  persistence across server restarts.

## Project structure

```
CMakeLists.txt            build definition
src/
  book.h                  Book data type
  book_store.h/.cpp       thread-safe SQLite storage layer
  json_book.h/.cpp        JSON parsing/serialization (cJSON)
  book_server.h/.cpp      HTTP routes (cpp-httplib)
  main.cpp                CLI entry point (port/host/db options)
tests/
  test_book_api.cpp       unit + integration test suite
third_party/
  httplib/                cpp-httplib v0.70.0 (MIT)
  cJSON/                  cJSON v1.7.19 (MIT)
```

## Design notes

- **Concurrency**: cpp-httplib serves each connection on its own thread;
  `BookStore` serializes all database access with a mutex, so a single
  connection/handle is shared safely.
- **Errors**: genuine database failures map to `500` with a JSON error body;
  validation problems to `400`; missing books to `404`. Framework-level
  errors (unmatched routes, oversized payloads > 10 MiB) also return JSON.
- **Identifiers**: book ids are SQLite `INTEGER PRIMARY KEY AUTOINCREMENT`
  values, exposed as JSON numbers.
