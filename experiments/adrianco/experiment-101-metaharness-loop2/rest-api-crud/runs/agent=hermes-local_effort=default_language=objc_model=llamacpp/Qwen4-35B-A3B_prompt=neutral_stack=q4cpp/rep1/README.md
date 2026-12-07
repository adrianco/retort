# Book Collection REST API (Objective-C)

A dependency-light REST API for managing a book collection, written in
Objective-C. It uses a hand-rolled BSD-socket HTTP/1.1 server and SQLite
(for the `libsqlite3` system library) for storage. No third-party packages
are required — just the Xcode command-line tools.

## Requirements

- macOS with Xcode (or Command Line Tools) installed — provides `clang` and
  the Foundation framework.
- `libsqlite3` (ships with macOS).

Verify with:

```sh
clang --version
xcode-select -p
```

## Build

```sh
make            # builds the ./bookapi server binary
```

## Run

```sh
./bookapi --port 8080 --db books.db
```

Options:

| Flag    | Default    | Description                                   |
|---------|------------|-----------------------------------------------|
| `--port`| `8080`     | Port to listen on (`0` picks any free port).  |
| `--db`  | `books.db` | Path to the SQLite database file.             |

The database schema is created automatically on first run. Stop the server
with `Ctrl-C` (SIGINT) or `SIGTERM`.

## Test

```sh
make test
```

This compiles and runs `./bookapi-tests`, a standalone test runner (no XCTest
dependency) covering three suites:

1. **TestBookValidation** — unit tests for JSON → `Book` parsing and the
   required-field rules.
2. **TestBookStore** — unit tests for SQLite CRUD and the author filter.
3. **TestHTTPIntegration** — integration tests that start a real server on an
   ephemeral port and drive it over HTTP with `NSURLSession`.

Exit code is `0` when all checks pass, `1` otherwise.

## Endpoints

All responses are JSON. Request bodies for create/update must be JSON objects.

| Method | Path          | Description                         | Success |
|--------|---------------|-------------------------------------|---------|
| GET    | `/health`     | Health check                        | 200     |
| POST   | `/books`      | Create a book                       | 201     |
| GET    | `/books`      | List books (`?author=` filter)      | 200     |
| GET    | `/books/{id}` | Get one book                        | 200     |
| PUT    | `/books/{id}` | Update a book                       | 200     |
| DELETE | `/books/{id}` | Delete a book                       | 200     |

Error responses use `400` (validation/bad input), `404` (not found),
`405` (method not allowed), and `500` (storage failure), each with an
`{"error": "..."}` body.

### Book fields

| Field  | Type    | Required | Notes                          |
|--------|---------|----------|--------------------------------|
| title  | string  | yes      |                                |
| author | string  | yes      |                                |
| year   | integer | no       |                                |
| isbn   | string  | no       |                                |

`id` is assigned by the server.

### Examples

```sh
# Health
curl http://localhost:8080/health

# Create
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'

# List all / filter by author
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=J.R.R.%20Tolkien'

# Get / update / delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937}'
curl -X DELETE http://localhost:8080/books/1
```

The `author` filter is an exact, case-insensitive match. URL-encode spaces
as `%20` (or `+`).

## Project layout

```
Sources/
  Book.h/.m         Model + JSON validation
  BookStore.h/.m    SQLite persistence layer
  BookAPI.h/.m      Request routing → JSON responses
  HTTPServer.h/.m   Minimal BSD-socket HTTP/1.1 server
  main.m            CLI entry point
Tests/
  BookTests.m       Standalone test runner
Makefile
```

## Cleanup

```sh
make clean          # removes binaries and the default books.db
```