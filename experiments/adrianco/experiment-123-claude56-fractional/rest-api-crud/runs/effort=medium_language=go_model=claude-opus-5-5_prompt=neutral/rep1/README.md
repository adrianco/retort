# Book Collection REST API (Go)

A small REST service for managing books, built with Go's standard library
`net/http` router (Go 1.22+ method/path patterns) and SQLite via the pure-Go
driver `modernc.org/sqlite` (no CGO or C compiler needed).

## Requirements

- Go 1.22 or newer

## Setup & run

```sh
go mod download
go run .
# or
go build -o bookapi . && ./bookapi
```

Configuration (environment variables):

| Variable  | Default    | Description              |
|-----------|------------|--------------------------|
| `ADDR`    | `:8080`    | Listen address           |
| `DB_PATH` | `books.db` | SQLite database file     |

The table is created automatically on startup.

## Endpoints

| Method | Path          | Description                               | Success |
|--------|---------------|-------------------------------------------|---------|
| GET    | `/health`     | Health check (pings the database)         | 200     |
| POST   | `/books`      | Create a book                             | 201     |
| GET    | `/books`      | List books; `?author=` filter (case-insensitive exact match) | 200 |
| GET    | `/books/{id}` | Get a book                                | 200     |
| PUT    | `/books/{id}` | Replace a book's fields                   | 200     |
| DELETE | `/books/{id}` | Delete a book                             | 204     |

Book JSON:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}
```

Validation (POST and PUT):
- `title` and `author` are required (non-blank)
- `year` optional, must be between 0 and next year
- `isbn` optional; if present must have 10 or 13 digits (hyphens/spaces allowed, ISBN-10 may end in `X`)
- unknown fields and malformed JSON are rejected

Errors: `400` for invalid input/IDs (with a `fields` map for validation errors),
`404` for missing books, `405` for unsupported methods, `500` for server errors.
All error bodies look like `{"error": "..."}`.

## Examples

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
curl localhost:8080/books
curl 'localhost:8080/books?author=Frank%20Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -X DELETE localhost:8080/books/1
curl localhost:8080/health
```

## Tests

```sh
go test -v ./...
```

Tests exercise the full HTTP stack against a temporary SQLite file: health check,
full CRUD lifecycle, author filtering, validation errors, 404/bad-ID handling,
persistence across restarts, and ISBN validation.

## Layout

- `main.go` – configuration and server startup
- `handlers.go` – HTTP routing, validation, JSON responses
- `store.go` – SQLite persistence
- `main_test.go` – integration tests
