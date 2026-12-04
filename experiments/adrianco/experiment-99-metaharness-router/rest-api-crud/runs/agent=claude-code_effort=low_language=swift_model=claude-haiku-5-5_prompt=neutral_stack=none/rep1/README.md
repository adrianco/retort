# BookAPI

A REST API for managing a book collection, written in Swift with
[Hummingbird 2](https://github.com/hummingbird-project/hummingbird) and stored in SQLite.

## Requirements

- Swift 6.x toolchain (developed with Swift 6.4 on macOS 14+)
- SQLite3 (ships with macOS; on Linux install `libsqlite3-dev`)

## Build, test, run

```sh
swift build
swift test
swift run BookAPIServer
```

The server listens on `127.0.0.1:8080` by default.

Configuration via environment variables:

| Variable        | Default        | Purpose                                   |
|-----------------|----------------|-------------------------------------------|
| `PORT`          | `8080`         | Port to listen on                         |
| `BOOKS_DB_PATH` | `books.sqlite` | SQLite database file (created if missing) |

## Endpoints

| Method | Path          | Success | Description                                   |
|--------|---------------|---------|-----------------------------------------------|
| POST   | `/books`      | 201     | Create a book                                 |
| GET    | `/books`      | 200     | List books; optional `?author=` filter        |
| GET    | `/books/{id}` | 200     | Get one book                                  |
| PUT    | `/books/{id}` | 200     | Replace a book's fields                       |
| DELETE | `/books/{id}` | 204     | Delete a book                                 |
| GET    | `/health`     | 200     | Health check (`503` if the database is unreachable) |

### Book fields

| Field    | Type    | Required | Rules                                              |
|----------|---------|----------|----------------------------------------------------|
| `title`  | string  | yes      | Non-empty after trimming whitespace                |
| `author` | string  | yes      | Non-empty after trimming whitespace                |
| `year`   | integer | no       | 0–9999                                             |
| `isbn`   | string  | no       | ISBN-10 (last char may be `X`) or ISBN-13, hyphens/spaces allowed; checksum not verified |

`PUT` replaces all fields, so omitted optional fields are cleared.

### Examples

```sh
curl -X POST localhost:8080/books -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
curl 'localhost:8080/books?author=Frank%20Herbert'
curl -X PUT localhost:8080/books/1 -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE localhost:8080/books/1
```

### Errors

Errors are JSON: `{"error": "...", "details": [...]}`. `details` appears on
validation failures.

| Status | When                                                   |
|--------|--------------------------------------------------------|
| 400    | Malformed JSON, validation failure, non-integer id     |
| 404    | Book id does not exist                                 |
| 503    | Health check cannot reach the database                  |

## Layout

```
Package.swift
Sources/BookAPI/Book.swift        models and validation
Sources/BookAPI/BookStore.swift   SQLite persistence (actor)
Sources/BookAPI/Routes.swift      HTTP routes
Sources/BookAPIServer/main.swift  executable entry point
Tests/BookAPITests/               unit and in-process HTTP tests
```

## Tests

`swift test` runs seven XCTest cases. The HTTP tests drive the router in-process
via `HummingbirdTesting` against an in-memory SQLite database, so no port is opened.
