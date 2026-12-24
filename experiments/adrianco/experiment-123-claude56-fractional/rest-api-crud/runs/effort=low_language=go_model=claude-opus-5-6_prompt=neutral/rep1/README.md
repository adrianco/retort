# Books API

A REST API for managing a book collection, written in Go with the standard
library's `net/http` and SQLite (`modernc.org/sqlite`, pure Go: no C compiler needed).

## Setup and run

Requires the Go version in `go.mod` or later.

```sh
go mod download
go run .                              # port 8080, ./books.db
go run . -addr :9000 -db /tmp/my.db   # custom address and database
```

The database file and schema are created on first start.

## Test

```sh
go test ./...
```

## Endpoints

| Method | Path          | Success | Description |
|--------|---------------|---------|-------------|
| GET    | `/health`     | 200     | Health check, including the database (503 if unavailable) |
| POST   | `/books`      | 201     | Create a book |
| GET    | `/books`      | 200     | List books; `?author=` filters by full author name, ignoring ASCII case |
| GET    | `/books/{id}` | 200     | Get a book |
| PUT    | `/books/{id}` | 200     | Replace a book; omitted optional fields are reset |
| DELETE | `/books/{id}` | 204     | Delete a book |

### Book fields

| Field    | Type    | Rules |
|----------|---------|-------|
| `id`     | integer | Assigned by the server; ignored in requests |
| `title`  | string  | Required, not blank |
| `author` | string  | Required, not blank |
| `year`   | integer | Optional, 0–9999; defaults to 0 (unknown) |
| `isbn`   | string  | Optional; format is not checked |

### Errors

Errors are JSON, with `fields` present for validation failures:

```json
{"error": "validation failed", "fields": {"title": "title is required"}}
```

Statuses: 400 invalid body or ID, 404 not found, 405 method not allowed,
413 body over 1 MiB, 500 internal error.

## Example

```sh
curl -i -X POST localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Frank%20Herbert'
curl -X PUT localhost:8080/books/1 -d '{"title":"Dune","author":"Frank Herbert","year":1966}'
curl -i -X DELETE localhost:8080/books/1
```
