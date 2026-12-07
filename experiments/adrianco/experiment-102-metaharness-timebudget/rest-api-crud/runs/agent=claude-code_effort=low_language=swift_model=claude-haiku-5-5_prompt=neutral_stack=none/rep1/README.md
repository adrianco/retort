# Book Collection API

A REST API for managing a book collection, written in Swift with
[Hummingbird 2](https://github.com/hummingbird-project/hummingbird) and persisted in
SQLite (via the system `SQLite3` library).

## Requirements

- macOS 14+ with Xcode 16+ / Swift 5.10+ toolchain (`swift --version`)
- Network access on first build, so Swift Package Manager can fetch Hummingbird

## Build and test

```bash
swift build
swift test
```

## Run

```bash
swift run BookAPI
```

Configuration is read from environment variables:

| Variable        | Default        | Purpose                          |
|-----------------|----------------|----------------------------------|
| `BOOKS_DB_PATH` | `books.sqlite` | SQLite database file (created if missing) |
| `HOST`          | `127.0.0.1`    | Interface to bind                |
| `PORT`          | `8080`         | Port to listen on                |

## Data model

| Field    | Type    | Required | Notes                                        |
|----------|---------|----------|----------------------------------------------|
| `id`     | integer | (server) | Assigned on create                           |
| `title`  | string  | yes      | Trimmed, 1–500 characters                    |
| `author` | string  | yes      | Trimmed, 1–500 characters                    |
| `year`   | integer | no       | Between 1000 and 9999                        |
| `isbn`   | string  | no       | ISBN-10 or ISBN-13; hyphens/spaces stripped, check digit verified |

## Endpoints

| Method   | Path          | Success          | Description                              |
|----------|---------------|------------------|------------------------------------------|
| `POST`   | `/books`      | `201 Created`    | Create a book                            |
| `GET`    | `/books`      | `200 OK`         | List books; optional `?author=` filter (case-insensitive exact match) |
| `GET`    | `/books/{id}` | `200 OK`         | Get one book                             |
| `PUT`    | `/books/{id}` | `200 OK`         | Replace a book (full representation, same validation as create) |
| `DELETE` | `/books/{id}` | `204 No Content` | Delete a book                            |
| `GET`    | `/health`     | `200 OK`         | Health check: `{"status":"ok"}`          |

Errors are JSON: `{"error": "...", "details": [...]}`. Status codes:
`400` for validation or malformed input (invalid JSON, non-integer id),
`404` for an unknown id, `500` for unexpected server errors.

`PUT` replaces every field, so omitted `year` or `isbn` clears them.

## Examples

```bash
# Create
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

# List / filter
curl 'localhost:8080/books'
curl 'localhost:8080/books?author=Frank%20Herbert'

# Get, update, delete
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert"}'
curl -X DELETE localhost:8080/books/1

# Health
curl localhost:8080/health
```

## Project layout

```
Package.swift
Sources/
  BookAPICore/        Library: models, validation, SQLite store, routes
    Book.swift          Book, BookInput, BookDraft
    BookValidator.swift Validation and ISBN checks
    BookStore.swift     SQLite persistence (actor)
    Routes.swift        HTTP endpoints and error mapping
    Application.swift   Application factory
  BookAPI/            Executable entry point (main.swift)
Tests/
  BookAPITests/       Validator, store, and HTTP integration tests
```

## Tests

The suite has 14 tests across three groups:

- `BookValidatorTests`: required fields, normalization, year and ISBN rules
- `BookStoreTests`: SQLite CRUD and author filtering against an in-memory database
- `APITests`: end-to-end HTTP tests (in-process, via `HummingbirdTesting`) covering
  the CRUD lifecycle, filtering, health check, and error status codes
