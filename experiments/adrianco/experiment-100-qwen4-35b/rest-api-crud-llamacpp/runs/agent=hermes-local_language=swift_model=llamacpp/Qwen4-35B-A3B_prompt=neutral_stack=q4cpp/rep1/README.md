# Book API

A REST API service for managing a book collection, built with **Swift** and
**Vapor 4**, backed by **SQLite** (via [GRDB](https://github.com/groue/GRDB.swift)).

## Requirements

- Swift 6.0+ toolchain (developed and tested with Swift 6.4 / Xcode 27)
- macOS 14+ (Vapor 4 / GRDB 7 also run on other supported platforms)
- No external services: the database is a local SQLite file

## Setup & Run

```bash
swift build
swift run book-api
```

The server listens on `http://127.0.0.1:8080` by default.

### Configuration (environment variables)

| Variable         | Default      | Description                          |
|------------------|--------------|--------------------------------------|
| `PORT`           | `8080`       | Port to listen on                    |
| `BOOKS_DB_PATH`  | `books.db`   | Path to the SQLite database file     |

Example:

```bash
PORT=3000 BOOKS_DB_PATH=/tmp/books.db swift run book-api
```

The SQLite file (and its table) is created automatically on first start.

## Running Tests

```bash
swift test
```

The suite contains unit tests for the persistence layer and in-process
integration tests that boot the full Vapor application and exercise every
endpoint. Each test runs against a fresh in-memory SQLite database, so no
files are touched and tests are fully isolated.

## Endpoints

| Method | Path         | Description                                | Success |
|--------|--------------|--------------------------------------------|---------|
| GET    | `/health`    | Health check                               | `200`   |
| POST   | `/books`     | Create a book                              | `201`   |
| GET    | `/books`     | List all books (optional `?author=` filter)| `200`   |
| GET    | `/books/{id}`| Get one book                               | `200`   |
| PUT    | `/books/{id}`| Update a book (partial)                    | `200`   |
| DELETE | `/books/{id}`| Delete a book                              | `204`   |

Error responses use the envelope `{"error": "<message>"}` with the appropriate
status code: `400` for validation/decoding problems, `404` for missing books
and unknown routes, `500` for unexpected failures.

### Book JSON shape

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441172719"
}
```

`year` and `isbn` are optional (may be `null`); `id` is assigned by the server.

### GET /health

```bash
curl http://127.0.0.1:8080/health
# {"status":"ok"}
```

### POST /books

`title` and `author` are required (non-empty after trimming whitespace);
`year` and `isbn` are optional. Returns `201` with a `Location` header.

```bash
curl -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
```

### GET /books

Returns all books as a JSON array, ordered by `id`.

```bash
curl http://127.0.0.1:8080/books
```

Optional `?author=*** filter is a **case-insensitive substring (contains)
match** on the author name, so `?author=tolkien` finds books by
"J.R.R. Tolkien". An empty value means "no filter".

```bash
curl 'http://127.0.0.1:8080/books?author=frank%20herbert'
```

### GET /books/{id}

```bash
curl http://127.0.0.1:8080/books/1
```

### PUT /books/{id}

Partial update: only the fields present in the JSON body are changed; the
others keep their current values. At least one of `title`, `author`, `year`,
`isbn` must be provided. A provided `title`/`author` must be a non-empty
string.

```bash
curl -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune (Reissue)","year":1980}'
```

### DELETE /books/{id}

```bash
curl -X DELETE http://127.0.0.1:8080/books/1
# 204 No Content
```

## Project Layout

```
Package.swift
Sources/
  BookAPI/            # executable entry point (PORT / BOOKS_DB_PATH handling)
    entrypoint.swift
  BookAPIKit/         # library: models, persistence, routes
    Book.swift        # Book + BookPayload (request/response models)
    BookStore.swift   # SQLite persistence layer (GRDB)
    BookRoutes.swift  # route registration, validation, error mapping
Tests/
  BookAPIKitTests/
    BookStoreTests.swift  # unit tests for the persistence layer
    RoutesTests.swift     # HTTP integration tests for every endpoint
```

## Design Notes

- **Vapor 4 + GRDB**: Vapor provides the HTTP server, routing, and JSON
  content handling; GRDB wraps SQLite with a thread-safe `DatabaseQueue`, so
  one `BookStore` instance is safely shared across event-loop threads.
- **Content-Type-independent JSON decoding**: request bodies are decoded with a
  plain `JSONDecoder`, so clients that omit or mislabel `Content-Type` (e.g.
  `curl -d` without `-H`) still work; malformed JSON yields `400`.
- **Validation**: `title` and `author` are required on create and must be
  non-empty after trimming; unknown JSON fields are ignored; wrong-typed
  fields yield `400`.
- **In-process tests**: integration tests use Vapor's bundled `VaporTesting`
  library (`withApp` + in-memory responder), so no ports are bound and no
  server lifecycle management is needed.