# Book Collection API

A small REST API for managing a collection of books, written in Go using only
the standard library's `net/http` router plus an embedded SQLite database.

- **Language / framework:** Go (≥ 1.26), standard library `net/http`
  (method + path-parameter routing, available since Go 1.22)
- **Storage:** SQLite via [`modernc.org/sqlite`](https://pkg.go.dev/modernc.org/sqlite),
  a pure-Go driver — **no cgo or C toolchain needed**
- **Format:** JSON requests and responses with conventional HTTP status codes

## Setup and run

Requirements: Go 1.26 or newer (required by the SQLite driver; developed on 1.27).

```sh
go mod download        # fetch dependencies (also happens automatically on build)
go run .               # listens on :8080, stores data in ./books.db
```

Or build a binary:

```sh
go build -o bookapi .
./bookapi
```

### Configuration

Environment variables (all optional):

| Variable  | Default    | Description                                              |
|-----------|------------|----------------------------------------------------------|
| `ADDR`    | `:8080`    | Listen address, e.g. `127.0.0.1:9000`. Wins over `PORT`. |
| `PORT`    | `8080`     | Listen port, shorthand for `ADDR=:<PORT>`.               |
| `DB_PATH` | `books.db` | SQLite file path. `:memory:` gives a throwaway database. |

The database file and schema are created on first start. The server shuts down
gracefully on `SIGINT` / `SIGTERM`.

## Run the tests

```sh
go test ./...            # run everything
go test -race ./...      # with the race detector
go test -v -run TestListBooks ./...
```

The tests use in-memory SQLite databases (and a temp-dir file database for the
persistence test), so they need no setup and leave nothing behind.

## API

All responses are JSON (`Content-Type: application/json`). Errors have the form

```json
{ "error": "validation failed", "details": { "title": "is required" } }
```

(`details` is present only for validation failures.)

### The book resource

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593",
  "created_at": "2026-01-02T15:04:05.123456Z",
  "updated_at": "2026-01-02T15:04:05.123456Z"
}
```

| Field    | Required | Rules                                                              |
|----------|----------|--------------------------------------------------------------------|
| `title`  | **yes**  | Non-blank after trimming whitespace, ≤ 500 characters              |
| `author` | **yes**  | Non-blank after trimming whitespace, ≤ 255 characters              |
| `year`   | no       | Integer 0–9999; `0` (the default) means unknown                    |
| `isbn`   | no       | Free-form string, ≤ 32 characters (not checksum-validated, not unique) |

`id`, `created_at` and `updated_at` are assigned by the server and ignored if
sent by the client. Unknown JSON fields are ignored.

### Endpoints

| Method   | Path           | Description                          | Success               |
|----------|----------------|--------------------------------------|-----------------------|
| `GET`    | `/health`      | Health check (also pings the DB)     | `200`                 |
| `POST`   | `/books`       | Create a book                        | `201` + `Location`    |
| `GET`    | `/books`       | List books; optional `?author=`      | `200`                 |
| `GET`    | `/books/{id}`  | Get one book                         | `200`                 |
| `PUT`    | `/books/{id}`  | Replace a book                       | `200`                 |
| `DELETE` | `/books/{id}`  | Delete a book                        | `204` (no body)       |

Details worth knowing:

- **`GET /books`** returns a JSON array ordered by `id` (`[]` when empty).
  `?author=` filters on an **exact, case-insensitive** match of the full author
  name (`?author=george%20orwell`); an empty value means no filter.
- **`PUT /books/{id}`** is a *full replacement*: `title` and `author` are
  required again, and omitted optional fields (`year`, `isbn`) are reset to
  their defaults. It never creates a book; an unknown id is `404`.
- **`GET /health`** returns `{"status":"ok"}`, or `503` with
  `{"status":"unavailable"}` if the database can't be reached.

### Status codes

| Code  | When                                                                  |
|-------|-----------------------------------------------------------------------|
| `200` | Successful read or update                                             |
| `201` | Book created                                                          |
| `204` | Book deleted                                                          |
| `400` | Validation failure, malformed/empty/mistyped JSON, or non-positive-integer `{id}` |
| `404` | No such book, or unknown route                                        |
| `405` | Wrong method for a known route (an `Allow` header is included)        |
| `413` | Request body larger than 1 MiB                                        |
| `500` | Unexpected server error (details are logged, not returned)            |
| `503` | `/health` only: database unreachable                                  |

## Examples

```sh
# Create
curl -i -X POST localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List all, then filter by author
curl localhost:8080/books
curl 'localhost:8080/books?author=Frank%20Herbert'

# Get, update, delete
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 \
  -d '{"title":"Dune","author":"Frank Herbert","year":1966,"isbn":"978-0441013593"}'
curl -i -X DELETE localhost:8080/books/1

# Validation error -> 400
curl -i -X POST localhost:8080/books -d '{"title":"No author"}'
# {"error":"validation failed","details":{"author":"is required"}}

# Health
curl localhost:8080/health
```

## Project layout

| File               | Purpose                                                          |
|--------------------|------------------------------------------------------------------|
| `main.go`          | Config from env, server startup, graceful shutdown               |
| `handlers.go`      | Routes, request decoding, JSON responses, logging/recover middleware |
| `store.go`         | SQLite persistence (schema, CRUD, `ErrNotFound`)                 |
| `book.go`          | `Book` / `BookInput` types and validation                        |
| `handlers_test.go` | HTTP-level integration tests (every endpoint, error paths, concurrency) |
| `store_test.go`    | Store tests (persistence across reopen, not-found, id behaviour) and validation unit tests |

## Design notes

- The SQL pool is limited to one connection. SQLite permits a single writer
  anyway, and it keeps `:memory:` databases (which are per-connection) working.
  File databases use WAL mode and a 5 s busy timeout.
- All SQL uses bound parameters; the author filter is not string-built.
- IDs come from `AUTOINCREMENT`, so a deleted book's id is never reused.
- ISBNs are deliberately not required to be unique or checksum-valid, so that
  records for editions with missing or non-standard ISBNs can still be stored.
