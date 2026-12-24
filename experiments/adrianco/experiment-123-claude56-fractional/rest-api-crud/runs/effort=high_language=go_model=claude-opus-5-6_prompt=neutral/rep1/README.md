# Book Collection API

A REST service for managing books, written in Go with the standard library's
`net/http` router and SQLite storage. The SQLite driver
([modernc.org/sqlite](https://pkg.go.dev/modernc.org/sqlite)) is pure Go, so no
C compiler or SQLite installation is needed.

## Setup and run

Requires Go 1.27.4 or later (the version declared in `go.mod`).

```sh
go build -o bookapi .
./bookapi                             # port 8080, data in ./books.db
./bookapi -addr :9000 -db /tmp/my.db  # custom address and database file
```

The database file and its schema are created on first start. Ctrl-C or SIGTERM
shuts the server down gracefully. The API has no authentication.

## Test

```sh
go test ./...
```

## Endpoints

| Method | Path          | Success                          | Errors        |
|--------|---------------|----------------------------------|---------------|
| GET    | `/health`     | 200 `{"status":"ok"}`            | 503           |
| POST   | `/books`      | 201, book, `Location` header     | 400, 413      |
| GET    | `/books`      | 200, array of books ordered by ID |              |
| GET    | `/books/{id}` | 200, book                        | 400, 404      |
| PUT    | `/books/{id}` | 200, updated book                | 400, 404, 413 |
| DELETE | `/books/{id}` | 204, no body                     | 400, 404      |

Unsupported methods return 405, and unexpected failures return 500.

`GET /books?author=Jane%20Austen` returns only books by that author. The whole
name must match; ASCII letter case is ignored.

### Book fields

| Field    | Type    | Rules                                         |
|----------|---------|-----------------------------------------------|
| `id`     | integer | assigned by the server; ignored in requests   |
| `title`  | string  | required, not blank                           |
| `author` | string  | required, not blank                           |
| `year`   | integer | optional, 0–9999; 0 means not specified       |
| `isbn`   | string  | optional; format and uniqueness aren't checked |

Surrounding whitespace is trimmed from strings, and unknown fields are ignored.
PUT replaces the whole book, so omitted optional fields are cleared.

### Errors

Errors are JSON. Validation errors also list the offending fields:

```json
{"error": "validation failed", "fields": {"title": "is required"}}
```

### Examples

```sh
curl -i -X POST localhost:8080/books \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Frank%20Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -i -X DELETE localhost:8080/books/1
```

## Layout

- `main.go`: flags, server start-up and shutdown
- `api.go`: routes, validation and JSON responses
- `store.go`: SQLite storage
- `api_test.go`: integration tests running HTTP requests against a real database file
