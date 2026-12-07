# Book Collection REST API

A small REST API for managing a book collection, written in **C** with
**SQLite** for storage. It has no dependencies beyond a C compiler, a
POSIX system, and `libsqlite3` — the HTTP layer is implemented directly
on POSIX sockets.

## Requirements

- macOS or Linux
- A C compiler (clang or gcc) with C11 support
- `libsqlite3` (preinstalled on macOS; on Debian/Ubuntu: `apt install libsqlite3-dev`, on RHEL: `dnf install sqlite-devel`)
- `curl` and `bash` (for the test suite only)

## Build

```sh
make
```

This produces the `bookserver` executable. Build flags can be overridden,
e.g. `make CFLAGS='-std=c11 -Wall -Wextra -O0 -g'`.

## Run

```sh
./bookserver                      # listens on :8080, stores data in ./books.db
./bookserver --port 3000          # custom port
./bookserver --db /tmp/books.db   # custom database file
```

Environment variables `PORT` and `DB_PATH` are also honoured (command-line
flags win over environment variables). Stop the server with Ctrl-C or
`SIGTERM`; the SQLite connection is closed cleanly.

## Endpoints

All responses are JSON. Errors are returned as `{"error": "<message>"}`
with an appropriate status code.

| Method | Path         | Description                                     | Success |
|--------|--------------|-------------------------------------------------|---------|
| GET    | `/health`    | Health check                                    | 200     |
| POST   | `/books`     | Create a book                                   | 201     |
| GET    | `/books`     | List all books (`?author=` filter)              | 200     |
| GET    | `/books/{id}`| Fetch one book                                  | 200     |
| PUT    | `/books/{id}`| Replace a book                                  | 200     |
| DELETE | `/books/{id}`| Delete a book                                   | 204     |

### Book object

```json
{"id": 1, "title": "The Hobbit", "author": "J. R. R. Tolkien", "year": 1937, "isbn": "978-0547928227"}
```

`year` and `isbn` may be `null`. `id` is assigned by the server.

### Validation rules

- `title` and `author` are **required** and must be non-empty strings
  (400 otherwise, on both POST and PUT).
- `year`, if present, must be an integer (400 otherwise).
- `isbn`, if present, must be a string (400 otherwise).
- Unknown fields are ignored; `PUT` replaces the whole book (omitting
  `year`/`isbn` clears them).
- Malformed JSON, a non-numeric id, or a missing book yield 400/404.

### `?author=` filter

`GET /books?author=tolkien` matches books whose author contains the given
text, case-insensitively. The value is URL-decoded (`%20` for spaces), and
`%`, `_`, `\` inside the value are treated literally.

### Examples

```sh
# health check
curl http://localhost:8080/health
# => {"status":"ok"}

# create
curl -i -X POST http://localhost:8080/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"Neuromancer","author":"William Gibson","year":1984,"isbn":"978-0441569564"}'
# => 201 Created, Location: /books/1, body is the new book

# list / filter
curl 'http://localhost:8080/books'
curl 'http://localhost:8080/books?author=gibson'
# => {"books":[...],"count":N}

# fetch one
curl http://localhost:8080/books/1

# update (full replace)
curl -X PUT http://localhost:8080/books/1 \
     -H 'Content-Type: application/json' \
     -d '{"title":"Neuromancer (Anniversary Edition)","author":"William Gibson","year":1984}'

# delete
curl -i -X DELETE http://localhost:8080/books/1
# => 204 No Content
```

## Tests

```sh
make test
```

The suite (`tests/run_tests.sh`) starts the server on a random port with a
throwaway database and runs 40 integration assertions covering: the health
check, creation, all validation rules (missing/empty title or author,
invalid JSON, missing body), listing, the case-insensitive author filter,
fetch/update/delete including 404 and 400 cases, method routing (405),
Unicode and JSON-escape round-trips, and persistence across a server
restart. It exits non-zero if any assertion fails.

## Project layout

```
src/bookserver.c   entire server: HTTP parsing, routing, JSON, SQLite layer
tests/run_tests.sh integration test suite (curl-based)
Makefile           build / test / clean
```

## Design notes

- Single-process, connection-at-a-time server (one request per connection,
  `Connection: close`). Fine for a small service or demo; put it behind a
  reverse proxy or add threading if concurrency is needed.
- The JSON parser accepts flat objects only (sufficient for this API) and
  handles `\uXXXX` escapes including surrogate pairs.
- All SQL uses prepared statements with bound parameters; the LIKE filter
  escapes `%`, `_` and `\`.
- Request bodies are capped at 16 MiB and headers at 64 KiB.