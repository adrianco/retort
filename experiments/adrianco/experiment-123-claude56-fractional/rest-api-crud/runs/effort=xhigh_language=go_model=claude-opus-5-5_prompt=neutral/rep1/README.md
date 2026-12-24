# Book Collection API

A small REST service for managing a book collection, written in Go. It stores
data in an embedded SQLite database and returns JSON.

- **HTTP:** Go standard library `net/http`. It uses the method- and
  wildcard-aware `ServeMux` patterns from Go 1.22+, so there is no web framework
  dependency.
- **Storage:** SQLite via [`modernc.org/sqlite`](https://pkg.go.dev/modernc.org/sqlite),
  a pure-Go driver. **No CGO or C compiler is needed.**

## Requirements

- Go 1.22 or newer (developed and tested with Go 1.27)

## Setup and run

```sh
go mod download          # fetch dependencies
go run .                 # start on :8080 with ./books.db
```

Or build a binary:

```sh
go build -o bookapi .
./bookapi -addr :9090 -db /var/lib/bookapi/books.db
```

The database file and its schema are created automatically on first start.
Pass `-db :memory:` for a throwaway database that is discarded on exit.

### Configuration

| Flag    | Environment variable | Default    | Meaning                                  |
|---------|----------------------|------------|------------------------------------------|
| `-addr` | `ADDR` (or `PORT`)   | `:8080`    | Listen address. `PORT=9000` means `:9000`. |
| `-db`   | `DB_PATH`            | `books.db` | SQLite file path, or `:memory:`.           |

Flags take precedence over environment variables. The server logs each request
to stderr. On `SIGINT` or `SIGTERM` it shuts down gracefully, letting
in-flight requests finish.

## Running the tests

```sh
go test ./...            # all tests
go test -race -cover ./...
```

The tests need no running server or external database. Each one gets its own
in-memory database or temporary file. See [Tests](#tests) for what they cover.

## API

All responses, including errors, are `application/json`.

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593",
  "created_at": "2026-12-24T06:54:18.29837Z",
  "updated_at": "2026-12-24T06:54:18.29837Z"
}
```

| Field        | Type            | Client-writable | Rules                                                                |
|--------------|-----------------|-----------------|----------------------------------------------------------------------|
| `id`         | integer         | no              | Assigned by the server. Never reused after a delete.                 |
| `title`      | string          | yes             | **Required.** Surrounding whitespace is trimmed. At most 500 characters. |
| `author`     | string          | yes             | **Required.** Trimmed. At most 255 characters.                       |
| `year`       | integer or null | yes             | Optional. `null` when unknown. Must be between 1 and next year.      |
| `isbn`       | string          | yes             | Optional; `""` when absent. ISBN-10 or ISBN-13 format, with optional hyphens or spaces. |
| `created_at` | RFC 3339 time   | no              | Set on create.                                                       |
| `updated_at` | RFC 3339 time   | no              | Set on create and on every update.                                   |

Unknown or read-only fields in request bodies (such as `id`) are ignored. This
lets a client `GET` a book, change it, and `PUT` the whole object back. The ID
in the URL always decides which book is updated.

### Endpoints

| Method   | Path                  | Success                                          | Errors        |
|----------|-----------------------|--------------------------------------------------|---------------|
| `GET`    | `/health`             | `200 {"status":"ok","database":"ok"}`            | `503` if the database is unreachable |
| `POST`   | `/books`              | `201` + the created book + `Location: /books/{id}` | `400`, `413`  |
| `GET`    | `/books`              | `200` + array of books, ordered by id (`[]` if none) | —         |
| `GET`    | `/books?author=NAME`  | `200` + books by that author                     | —             |
| `GET`    | `/books/{id}`         | `200` + the book                                 | `404`         |
| `PUT`    | `/books/{id}`         | `200` + the updated book                         | `400`, `404`, `413` |
| `DELETE` | `/books/{id}`         | `204`, empty body                                | `404`         |

Notes:

- **`?author=` filter:** matches the whole author name exactly, but ignores
  case and surrounding whitespace. `?author=frank%20herbert` matches
  "Frank Herbert"; `?author=Frank` does not. An empty value returns all books.
- **`PUT` replaces the whole book.** The body must be a complete, valid book.
  An optional field left out (`year`, `isbn`) is cleared, and `title` and
  `author` are required just as they are for `POST`.
- **IDs that are not positive integers** (`/books/abc`, `/books/0`) get `404`,
  since they cannot name a book.
- **Other errors:** an unsupported method on a known path gets `405` with an
  `Allow` header. An unknown path gets `404`.

### Errors

Every error response has an `error` message. Validation failures (`400`) also
have a `fields` object that lists **every** invalid field at once:

```json
{
  "error": "validation failed",
  "fields": {
    "title": "title is required",
    "year": "year must be between 1 and 2027"
  }
}
```

Malformed bodies get a `400` that explains the problem. This covers empty
bodies, invalid JSON, a non-object body, a field of the wrong type (such as
`"year": "1965"`), and more than one JSON value. Bodies over 1 MiB get `413`.

### Examples

```sh
# Create
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List all / filter by author
curl localhost:8080/books
curl 'localhost:8080/books?author=Frank%20Herbert'

# Get one
curl localhost:8080/books/1

# Update (full replacement)
curl -X PUT localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0-441-01359-7"}'

# Delete
curl -i -X DELETE localhost:8080/books/1

# Health
curl localhost:8080/health
```

## Project layout

| File            | Contents                                                                |
|-----------------|-------------------------------------------------------------------------|
| `main.go`       | Configuration (flags/env), server startup, graceful shutdown            |
| `handlers.go`   | Routing, handlers, JSON decoding/encoding, logging and panic middleware |
| `validation.go` | Input normalization and validation rules                                |
| `store.go`      | SQLite schema and data access (`Store`)                                 |
| `*_test.go`     | Tests                                                                   |

## Design notes

- **One database connection.** SQLite allows only one writer at a time. The
  pool is capped at one connection, so concurrent requests wait their turn in
  Go instead of failing with `SQLITE_BUSY`. A test with 8 concurrent writers
  checks this. That is plenty for a book collection. A high-write workload
  would need a database server instead.
- **WAL mode** is enabled for file databases. Tools such as the `sqlite3` CLI
  can then read the database while the service is running.
- **Duplicate ISBNs are allowed.** A personal collection can hold more than one
  copy of the same edition.
- **ISBN check digits are not verified.** Only the format (10 or 13 digits) is
  checked. This catches obvious mistakes without rejecting a record over a
  check-digit typo.
- The schema also has `CHECK` constraints on `title` and `author`. These back
  up the validation in the HTTP layer.

## Tests

`go test ./...` runs more than 100 test cases:

- **`handlers_test.go`** runs end-to-end HTTP tests against a real
  `httptest.Server` with a real (in-memory) SQLite database:
  - the full create → get → list → update → delete lifecycle
  - the author filter
  - validation errors for each field
  - malformed bodies on both `POST` and `PUT`
  - full-replacement `PUT` semantics
  - `404` and `405` handling
  - health checks, both healthy and with the database down
  - panic recovery
- **`store_test.go`** covers the data layer:
  - CRUD and not-found errors
  - IDs not being reused
  - data persisting after the database is closed and reopened, with a path
    that contains spaces and `%`
  - concurrent writes
- **`validation_test.go`** has table-driven tests of the validation rules and
  the ISBN format check.
- **`main_test.go`** covers config precedence (flags over environment over
  defaults), graceful shutdown of the real server loop, and startup failure on
  an unusable database path.
