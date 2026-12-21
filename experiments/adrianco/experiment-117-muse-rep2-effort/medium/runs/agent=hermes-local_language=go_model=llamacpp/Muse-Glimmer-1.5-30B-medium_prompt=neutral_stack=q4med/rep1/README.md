# Book API

A REST API for managing a book collection, backed by SQLite.

## Tech

- Go (standard library `net/http` only — no web framework needed)
- `modernc.org/sqlite` — pure-Go SQLite driver (no CGO required)
- Data stored in a local `books.db` file

## Setup & run

Requires Go 1.21+.

    go mod tidy
    go run .

The server listens on `:8080` by default. Override with environment variables:

    PORT=3000 BOOKS_DB=data/books.db go run .

Build a binary:

    go build -o bookapi .
    ./bookapi

## Endpoints

| Method | Path          | Description                              | Success |
|--------|---------------|------------------------------------------|---------|
| GET    | `/health`     | Health check: `{"status":"ok"}`          | 200     |
| POST   | `/books`      | Create a book (`title`, `author` required; `year`, `isbn` optional) | 201 |
| GET    | `/books`      | List all books; optional `?author=` filter (case-insensitive substring) | 200 |
| GET    | `/books/{id}` | Get one book                             | 200     |
| PUT    | `/books/{id}` | Replace a book (same validation as POST) | 200     |
| DELETE | `/books/{id}` | Delete a book                            | 204     |

Errors are JSON: `{"error": "..."}`. Missing/invalid input returns `400`;
unknown IDs return `404`.

Example:

    curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
    curl 'localhost:8080/books?author=herbert'
    curl localhost:8080/books/1
    curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
      -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
    curl -X DELETE localhost:8080/books/1

## Tests

    go test ./...

Covers the health check, create/get/list (including the author filter),
input validation, update/delete, 404/400 handling, and persistence
across database reopen.
