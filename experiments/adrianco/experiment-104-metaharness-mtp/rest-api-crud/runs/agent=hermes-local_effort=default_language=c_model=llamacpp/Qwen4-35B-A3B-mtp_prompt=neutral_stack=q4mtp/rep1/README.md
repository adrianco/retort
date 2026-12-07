# Book Collection REST API (C)

A RESTful service for managing a book collection, written in plain C.
It embeds a minimal HTTP/1.1 server (POSIX sockets) and stores all data in
SQLite. The only external dependency is `libsqlite3` — no HTTP framework,
no JSON library; both are implemented in-tree (`src/http.c`, `src/json.c`).

## Requirements

- A C11 compiler (clang or gcc)
- SQLite development files (`sqlite3.h` + `libsqlite3`)
  - macOS: ships with the Command Line Tools SDK (`-lsqlite3` just works),
    or `brew install sqlite`
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
  - Fedora: `sudo dnf install sqlite-devel`
- `curl` and `bash` for the integration tests

## Build

```sh
make            # builds ./bookserver
make test       # builds everything, runs unit + integration tests
make run        # builds and starts the server on 127.0.0.1:8080
```

## Run

```sh
./bookserver [--port N] [--host ADDR] [--db PATH]
```

| Option    | Env variable | Default     | Meaning                     |
|-----------|--------------|-------------|-----------------------------|
| `--port`  | `BOOKS_PORT` | `8080`      | TCP port to listen on       |
| `--host`  | `BOOKS_HOST` | `127.0.0.1` | Address to bind             |
| `--db`    | `BOOKS_DB`   | `books.db`  | SQLite database file        |

The database (and its `books` table) is created on first start. Stop the
server with Ctrl-C / SIGTERM.

## API

All responses are JSON (`Content-Type: application/json`). Errors have the
shape `{"error": "<message>"}`.

| Method | Path             | Success | Notes                                    |
|--------|------------------|---------|------------------------------------------|
| GET    | `/health`        | 200     | `{"status":"ok"}`                        |
| POST   | `/books`         | 201     | Creates a book; sets `Location` header   |
| GET    | `/books`         | 200     | JSON array; optional `?author=` filter   |
| GET    | `/books/{id}`    | 200     | 404 if unknown, 400 if id not numeric    |
| PUT    | `/books/{id}`    | 200     | Full replacement (see semantics below)   |
| DELETE | `/books/{id}`    | 204     | 404 if unknown                           |

Unknown paths return 404; known paths with an unsupported method return 405
with an `Allow` header.

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`year` and `isbn` are `null` when not set.

### Validation

- `title` and `author` are **required** on POST and PUT: they must be
  present, be strings, and not be blank (whitespace-only). Violations
  return `400`.
- `year` is optional; if present it must be an integer (not a string, not a
  fractional number).
- `isbn` is optional; if present it must be a string.
- The request body must be a JSON object; malformed JSON returns `400`.

### PUT semantics

PUT replaces the whole book. `title` and `author` must be supplied again;
omitting `year`/`isbn` clears them to `null`.

### Author filter

`GET /books?author=<name>` filters by author, case-insensitively
(e.g. `?author=frank%20herbert`). Spaces may be encoded as `%20` or `+`.
An empty filter value (`?author=`) means "no filter". No matches return an
empty array `[]` with status 200.

## Examples

```sh
# health check
curl -i http://127.0.0.1:8080/health

# create
curl -i -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list (all / filtered)
curl 'http://127.0.0.1:8080/books'
curl 'http://127.0.0.1:8080/books?author=Frank%20Herbert'

# single book
curl http://127.0.0.1:8080/books/1

# update (full replacement)
curl -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune (Reissue)","author":"Frank Herbert","year":1990}'

# delete
curl -i -X DELETE http://127.0.0.1:8080/books/1
```

## Tests

`make test` runs both suites:

- **Unit tests** (`tests/test_api.c`, built as `./test_units`): drive the
  full request path — routing, validation, JSON parsing/escaping, and the
  SQLite layer — in-process against temporary databases. No sockets needed.
  Covers health, CRUD, all validation rules, the author filter (encoding,
  case-insensitivity, empty/no-match), routing errors, and JSON parser edge
  cases (escapes, surrogate pairs, malformed documents).
- **Integration tests** (`tests/test_integration.sh`): start the real
  `./bookserver` on a scratch database and exercise every endpoint over
  HTTP with `curl`, checking status codes, bodies, and headers
  (`Location`, `Allow`, `Content-Type`).

Run them individually with `make unit` / `make integration`.

## Project layout

```
src/json.[ch]    minimal JSON parser + string builder (responses)
src/db.[ch]      SQLite storage layer (schema + CRUD, prepared statements)
src/api.[ch]     routing, input validation, JSON response shaping
src/http.[ch]    minimal HTTP/1.1 server over POSIX sockets
src/main.c       CLI entry point (flags/env, signals, lifecycle)
tests/           unit tests (C) and end-to-end tests (bash + curl)
```

## Design notes

- **Single-threaded, one request per connection** (`Connection: close`).
  Sufficient for a local collection service and keeps the code free of
  concurrency bugs; SQLite is still opened in serialized (FULLMUTEX) mode.
- **Security-minded inputs**: all SQL goes through prepared statements;
  request bodies are capped at 1 MiB, headers at 256 KiB; per-connection
  I/O timeouts prevent stalled clients from blocking the server.
- The HTTP layer supports `Expect: 100-continue` and tolerates bare-LF
  line endings; `Transfer-Encoding: chunked` is not supported (send
  `Content-Length`, as curl and browsers do by default for small bodies).