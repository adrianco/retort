# Book API

A REST API for managing a book collection, written in Go using only the
standard library for HTTP (Go 1.22+ `net/http` ServeMux) and SQLite
storage via `github.com/mattn/go-sqlite3` (CGO required).

## Setup

Prerequisites: Go 1.22+ and a C compiler (for the SQLite driver).

```sh
go mod download
```

## Run

```sh
go run .            # listens on :8080, database at ./books.db
# or build a binary:
go build -o bookapi . && ./bookapi
```

Configuration via environment variables:

| Variable | Default    | Description                  |
|----------|------------|------------------------------|
| `PORT`   | `8080`     | Port the server listens on   |
| `DB_PATH`| `books.db` | Path to the SQLite database file |

The `books` table is created automatically on startup; data persists
across restarts.

## Endpoints

| Method | Path            | Description |
|--------|-----------------|-------------|
| `GET`  | `/health`       | Health check — `{"status":"ok"}` |
| `POST` | `/books`        | Create a book — `201` with the created book |
| `GET`  | `/books`        | List all books; `?author=` filters by author (case-insensitive substring match) |
| `GET`  | `/books/{id}`   | Get one book — `404` if not found |
| `PUT`  | `/books/{id}`   | Replace a book — `404` if not found |
| `DELETE` | `/books/{id}` | Delete a book — `204` on success, `404` if not found |

Book JSON shape:

```json
{"id": 1, "title": "Pride and Prejudice", "author": "Jane Austen", "year": 1813, "isbn": "978-0141439518"}
```

`title` and `author` are required (non-blank) on create and update;
violations and malformed JSON return `400` with a JSON `{"error": ...}`
body.

## Examples

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Pride and Prejudice","author":"Jane Austen","year":1813,"isbn":"978-0141439518"}'

curl localhost:8080/books
curl 'localhost:8080/books?author=Jane%20Austen'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Pride and Prejudice","author":"Jane Austen","year":1813,"isbn":"978-0141439518"}'
curl -X DELETE localhost:8080/books/1
curl localhost:8080/health
```

## Tests

```sh
go test ./...
```

Integration tests spin up a real HTTP server backed by a temporary
SQLite database and cover health, create/get, validation, listing with
the author filter, and update/delete (including 400/404 cases).
