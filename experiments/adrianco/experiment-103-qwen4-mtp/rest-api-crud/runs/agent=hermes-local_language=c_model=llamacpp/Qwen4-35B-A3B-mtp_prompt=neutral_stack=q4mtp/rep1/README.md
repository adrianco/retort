# Book Collection REST API

A small REST service for managing a book collection, written in **C** with
no dependencies beyond **libsqlite3** and the system C library (pthreads).
The HTTP server, JSON parser/serializer, and routing are all implemented
from scratch; SQLite provides the embedded database.

## Requirements

- A C compiler (clang or gcc) with GNU C11 support
- GNU make
- SQLite development library:
  - macOS: provided by the system SDK (nothing to install)
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
  - Fedora: `sudo dnf install sqlite-devel`
  - Alpine: `apk add sqlite-dev`

## Build

```sh
make            # builds ./bookapi
make test       # builds and runs the unit + integration test suite
make clean
```

## Run

```sh
./bookapi [--host ADDR] [--port PORT] [--db PATH]
```

| Option      | Default     | Meaning                                |
|-------------|-------------|----------------------------------------|
| `--host`    | `127.0.0.1` | Bind address (IPv4; `localhost` works) |
| `--port`    | `8080`      | TCP port (`0` picks an ephemeral port) |
| `--db`      | `books.db`  | SQLite database file (created if absent) |

Example:

```sh
./bookapi --port 8080 --db books.db
# book collection API listening on http://127.0.0.1:8080 (db: books.db)
```

Stop with Ctrl-C (SIGINT/SIGTERM); in-flight requests are drained before
the database is closed.

## Endpoints

All responses are JSON (`Content-Type: application/json; charset=utf-8`).
Errors have the shape `{"error": "<message>"}`.

| Method | Path          | Description                                    | Success |
|--------|---------------|------------------------------------------------|---------|
| GET    | `/health`     | Health check                                   | 200     |
| GET    | `/books`      | List all books (`?author=` filter supported)   | 200     |
| POST   | `/books`      | Create a book                                  | 201     |
| GET    | `/books/{id}` | Fetch one book                                 | 200     |
| PUT    | `/books/{id}` | Replace a book                                 | 200     |
| DELETE | `/books/{id}` | Delete a book                                  | 204     |

### Book representation

```json
{
  "id": 1,
  "title": "Neuromancer",
  "author": "William Gibson",
  "year": 1984,
  "isbn": "978-0441569564"
}
```

`year` and `isbn` are optional and serialize as `null` when unset.
`id` is assigned by the database.

### Validation rules

- `title` and `author` are **required** and must be non-blank strings.
- `year`, if present, must be a JSON number with an integer value.
- `isbn`, if present, must be a JSON string.
- Unknown fields are ignored.
- Malformed JSON, a non-object body, or a missing body is rejected.
- Violations return `400` with an explanatory `error` message.

### `?author=` filter

`GET /books?author=<name>` returns books whose author matches
`<name>` **exactly, case-insensitively**. The value is URL-decoded
(`%20` and `+` both mean space). An empty value (`?author=`) is treated
as "no filter".

### PUT semantics

`PUT /books/{id}` is a full replacement: the body must contain `title`
and `author`, and any omitted optional field (`year`, `isbn`) is cleared
to `null`.

### Other status codes

- `404` — unknown id, malformed id (non-numeric / non-positive), or unknown route
- `405` — known route, wrong method (includes an `Allow` header)
- `411` — POST/PUT without `Content-Length`
- `413` — request body larger than 1 MiB
- `500` — database error

## Examples

```sh
curl -s http://localhost:8080/health

curl -s -X POST http://localhost:8080/books \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

curl -s http://localhost:8080/books
curl -s "http://localhost:8080/books?author=Frank%20Herbert"
curl -s http://localhost:8080/books/1
curl -s -X PUT http://localhost:8080/books/1 \
     -d '{"title":"Dune","author":"Frank Herbert"}'
curl -s -i -X DELETE http://localhost:8080/books/1
```

## Tests

`make test` builds `test_book_api` and runs 23 tests:

- **JSON unit tests** — parsing objects/arrays/scalars, escape handling
  (including `\uXXXX` and surrogate pairs), rejection of malformed
  documents, number classification, and output escaping.
- **Validation unit tests** — required/blank fields, wrong types,
  non-object bodies, optional-field extraction.
- **HTTP integration tests** — the real server is started on an ephemeral
  port with a temporary SQLite database and exercised over loopback TCP:
  health check, create/read/update/delete flows, `Location` headers,
  status codes (200/201/204/400/404/405), the author filter (including
  case-insensitivity and URL encoding), UTF-8 round-trips, and data
  persistence across a server restart on the same database file.

## Source layout

```
src/util.c,h        growable string buffer, URL decoding helpers
src/json.c,h        minimal JSON parser and escaping serializer
src/store.c,h       SQLite persistence layer (schema + CRUD)
src/http_server.c,h threaded HTTP/1.1 server (request parsing, responses)
src/book_api.c,h    routing, handlers, input validation
src/main.c          CLI entry point
tests/              test suite (run via `make test`)
```

## Design notes

- One thread per connection; the SQLite handle is opened in serialized
  (full-mutex) mode with WAL journaling, so concurrent requests are safe.
- Request bodies are capped at 1 MiB and header sections at 64 KiB.
- The server speaks HTTP/1.1 and closes the connection after each
  response (`Connection: close`); keep-alive is not implemented.
- Binding is IPv4-only.