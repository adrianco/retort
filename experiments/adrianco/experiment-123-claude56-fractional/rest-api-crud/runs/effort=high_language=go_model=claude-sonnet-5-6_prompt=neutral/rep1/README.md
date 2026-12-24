# Book Collection API

A small REST API in Go (standard library `net/http`) storing books in SQLite.
It uses the pure-Go [`modernc.org/sqlite`](https://pkg.go.dev/modernc.org/sqlite)
driver, so no C compiler is needed.

## Setup and run

Requires the Go version named in `go.mod`, or newer.

```sh
go mod download
go run .                               # listens on :8080, stores data in books.db
go run . -addr :9000 -db /tmp/b.db     # or set ADDR and DB_PATH
```

Build a binary with `go build -o bookapi .`, and run the tests with `go test ./...`.

## Endpoints

| Method | Path          | Description                     | Success |
|--------|---------------|---------------------------------|---------|
| GET    | `/health`     | Health check (pings the database) | 200   |
| POST   | `/books`      | Create a book                   | 201     |
| GET    | `/books`      | List books; optional `?author=` | 200     |
| GET    | `/books/{id}` | Get one book                    | 200     |
| PUT    | `/books/{id}` | Replace a book                  | 200     |
| DELETE | `/books/{id}` | Delete a book                   | 204     |

A book looks like this:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}
```

### Rules

- `title` and `author` are required; surrounding whitespace is trimmed.
- `year` and `isbn` are optional (defaulting to `0` and `""`). `year` cannot be
  negative. `isbn` is stored as given, with no format or uniqueness check.
- `PUT` replaces the whole record, so omitted optional fields are reset.
- IDs are assigned by the server; an `id` in a request body is ignored, as are
  unknown fields.
- `?author=` matches the full name, ignoring ASCII case.
- Request bodies are limited to 1 MiB.

### Errors

Errors are JSON, with per-field detail for validation failures:

```json
{"error": "validation failed", "fields": {"title": "title is required"}}
```

Status codes: `400` invalid input or ID, `404` not found, `405` method not
allowed, `413` body too large, `500` storage failure, `503` unhealthy.

## Examples

```sh
curl -i -X POST localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Frank+Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -d '{"title":"Dune","author":"Frank Herbert","year":1966}'
curl -i -X DELETE localhost:8080/books/1
curl localhost:8080/health
```
