# Book API

A REST API service for managing a book collection, written in Go with a
SQLite storage backend.

## Features

- Full CRUD for books (title, author, year, ISBN)
- Filter the book list by author (`?author=`, case-insensitive substring match)
- Input validation: `title` and `author` are required
- Health check endpoint
- JSON responses with appropriate HTTP status codes
- Pure-Go SQLite driver ([modernc.org/sqlite](https://modernc.org/sqlite)) — no
  cgo, no C toolchain needed
- Standard library HTTP routing (Go 1.22+ `net/http` patterns); the only
  external dependency is the SQLite driver

## Requirements

- Go 1.23 or newer

## Setup and Run

```sh
# from the project directory
go mod download        # fetch dependencies (first time only)
go build -o bookapi .  # build the binary
./bookapi              # run; listens on :8080, stores data in ./books.db
```

Or simply:

```sh
go run .
```

### Configuration

| Setting | Flag    | Env variable | Default    |
|---------|---------|--------------|------------|
| Database file | `-db` | `DB_PATH` | `books.db` |
| Listen address | `-addr` | `ADDR` | `:8080` |

Example:

```sh
./bookapi -db /tmp/books.db -addr 127.0.0.1:9090
```

The SQLite file and schema are created automatically on first run.

## Endpoints

| Method | Path         | Description                          | Success | Errors |
|--------|--------------|--------------------------------------|---------|--------|
| GET    | `/health`    | Health check                         | 200     | —      |
| POST   | `/books`     | Create a book                        | 201     | 400    |
| GET    | `/books`     | List books (`?author=` filter)       | 200     | —      |
| GET    | `/books/{id}`| Get one book                         | 200     | 400, 404 |
| PUT    | `/books/{id}`| Replace a book                       | 200     | 400, 404 |
| DELETE | `/books/{id}`| Delete a book                        | 204     | 400, 404 |

All request and response bodies are JSON. Error responses have the shape
`{"error": "<message>"}`.

### Book representation

```json
{
  "id": 1,
  "title": "The Go Programming Language",
  "author": "Alan Donovan",
  "year": 2015,
  "isbn": "978-0134190440"
}
```

`year` and `isbn` are optional (they default to `0` and `""`). `title` and
`author` are required — requests missing them (or containing whitespace-only
values) are rejected with `400`. `PUT` replaces the whole book, so any fields
omitted from the payload reset to their defaults.

### Examples

```sh
# health check
curl http://localhost:8080/health

# create a book
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Go Programming Language","author":"Alan Donovan","year":2015,"isbn":"978-0134190440"}'

# list all books / filter by author
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=donovan'

# get, update, delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Go Programming Language, 2nd Edition","author":"Alan Donovan","year":2025,"isbn":"978-0000000000"}'
curl -X DELETE http://localhost:8080/books/1
```

## Tests

```sh
go test ./...
```

The suite covers the storage layer (unit tests in `store_test.go`) and the
full HTTP API via `net/http/httptest` (integration tests in `api_test.go`):
health check, creation, validation rules, listing with the author filter,
retrieval, updates, deletion, and method-not-allowed handling. Each test runs
against its own temporary SQLite database.

## Project layout

```
main.go       entry point: flags, database opening, server lifecycle
server.go     HTTP routing and handlers
store.go      SQLite storage layer (database/sql + modernc.org/sqlite)
models.go     Book type
api_test.go   HTTP integration tests
store_test.go storage-layer unit tests
```
