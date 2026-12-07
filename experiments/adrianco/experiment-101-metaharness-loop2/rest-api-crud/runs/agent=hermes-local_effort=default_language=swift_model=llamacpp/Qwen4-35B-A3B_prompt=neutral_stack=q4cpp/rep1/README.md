# Book API

A REST service for managing a book collection, written in pure Swift with **no
third-party dependencies**. It uses:

- **Network.framework** (`NWListener`) for a small HTTP/1.1 server
- **SQLite3** (bundled with macOS) for persistence
- **Foundation** for JSON encoding/decoding

## Requirements

- macOS with a Swift toolchain (Swift 5.9+; developed and tested with Swift 6.x)

## Build

```sh
swift build
```

## Run

```sh
swift run book-api
```

By default the server listens on port **8080** and stores books in
`./books.db` (created automatically on first run).

Configuration via environment variables:

| Variable  | Default    | Meaning                        |
| --------- | ---------- | ------------------------------ |
| `PORT`    | `8080`     | TCP port to listen on          |
| `DB_PATH` | `books.db` | Path to the SQLite database    |

Example:

```sh
PORT=9090 DB_PATH=/tmp/books.db swift run book-api
```

Or build a release binary and run it directly:

```sh
swift build -c release
.build/release/book-api
```

Stop the server with Ctrl-C.

## API

All responses are JSON; error responses look like `{"error": "<message>"}`.

| Method | Path          | Description                    | Success                  | Errors      |
| ------ | ------------- | ------------------------------ | ------------------------ | ----------- |
| GET    | `/health`     | Health check                   | `200` `{"status":"ok"}`  | —           |
| POST   | `/books`      | Create a book                  | `201` + `Location` header| `400`       |
| GET    | `/books`      | List books (`?author=` filter) | `200` JSON array         | —           |
| GET    | `/books/{id}` | Fetch one book                 | `200`                    | `404`       |
| PUT    | `/books/{id}` | Replace a book                 | `200`                    | `400`, `404`|
| DELETE | `/books/{id}` | Delete a book                  | `204` (no body)          | `404`       |

Unknown paths return `404`; known paths with an unsupported method return
`405` with an `Allow` header.

### Book model

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`id` is assigned by the server. `year` and `isbn` are optional (nullable).

### Validation rules

- `title` and `author` are **required** and must be non-empty strings
  (surrounding whitespace is trimmed).
- `year` must be an integer and `isbn` a string when present.
- A missing/invalid JSON body or wrong field types produce `400` with an
  explanatory message.
- `PUT /books/{id}` replaces the whole record: `title` and `author` are
  required, and omitted `year`/`isbn` are set to `null`.

### Author filter

`GET /books?author=Frank%20Herbert` returns books whose author matches
exactly, case-insensitively (whitespace around the value is ignored). An
empty `author=` value is treated as "no filter".

### Examples

```sh
# Health check
curl -i http://127.0.0.1:8080/health

# Create
curl -i -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List (optionally filtered by author)
curl -i http://127.0.0.1:8080/books
curl -i 'http://127.0.0.1:8080/books?author=Frank%20Herbert'

# Fetch one
curl -i http://127.0.0.1:8080/books/1

# Update
curl -i -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441413593"}'

# Delete
curl -i -X DELETE http://127.0.0.1:8080/books/1
```

## Tests

```sh
swift test
```

The suite covers three layers:

- **`BookStoreTests`** — unit tests against the SQLite repository: CRUD,
  sequential ids, case-insensitive author filtering, clearing optional
  fields, updating/deleting missing rows.
- **`BookRouterTests` + `HTTPRequestParserTests`** — unit tests for every
  route and status code (200/201/204/400/404/405), validation errors, and the
  HTTP request parser (partial input, query decoding, malformed requests).
- **`HTTPIntegrationTests`** — end-to-end tests: a real server on an
  ephemeral port backed by a real SQLite file, driven over HTTP with
  `URLSession` (health check, full CRUD cycle, author filter, error
  responses).

## Project layout

```
Package.swift
Sources/
  BookAPIKit/            # library: models, store, router, parser, server
    Book.swift
    BookStore.swift
    HTTPModels.swift
    HTTPRequestParser.swift
    APIError.swift
    BookRouter.swift
    HTTPServer.swift
  BookAPI/               # executable entry point
    main.swift
Tests/
  BookAPITests/
    BookStoreTests.swift
    BookRouterTests.swift
    HTTPRequestParserTests.swift
    HTTPIntegrationTests.swift
README.md
```

## Design notes

- The server handles one request per connection and replies with
  `Connection: close`; each connection runs on its own dispatch queue, and
  all database access is serialized inside `BookStore`, so concurrent
  requests are safe.
- The router is transport-agnostic (`HTTPRequest` in, `HTTPResponse` out),
  which keeps most behaviour testable without sockets.
- Data lives in a single SQLite table (`books`) created automatically on
  first run; the database file persists across restarts.