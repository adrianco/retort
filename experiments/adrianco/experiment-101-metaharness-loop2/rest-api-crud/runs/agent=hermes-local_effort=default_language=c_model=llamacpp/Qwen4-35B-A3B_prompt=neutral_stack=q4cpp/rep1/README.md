# bookstore — a REST API for managing a book collection

A small, dependency-light REST API written in **C** (C11, POSIX sockets +
pthreads) with **SQLite** for storage. The HTTP server, JSON parser and
storage layer are all implemented in this repository — the only external
libraries required are `libsqlite3` and the system pthread library.

## Requirements

- a C compiler (clang or gcc) and GNU make
- SQLite development files (`libsqlite3`)
  - macOS: ships with the system (`xcode-select --install` provides the SDK)
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
  - Homebrew: `brew install sqlite` (add `CPPFLAGS/LDFLAGS` if keg-only)

## Build

```sh
make            # builds bin/bookserver
make test       # builds and runs the full test suite
```

The build uses `-Wall -Wextra -Werror`; a clean tree produces no warnings.

## Run

```sh
./bin/bookserver                 # listens on :8080, stores data in ./books.db
./bin/bookserver -p 3000 -d /tmp/my.db
./bin/bookserver -p 0            # pick a free ephemeral port (prints the port)
```

Options:

| flag | meaning                       | default    |
|------|-------------------------------|------------|
| -p   | TCP port to listen on         | 8080       |
| -d   | SQLite database file path     | books.db   |
| -h   | show help                     |            |

The server shuts down cleanly on SIGINT/SIGTERM (Ctrl-C).

## API

All responses are JSON. Errors have the shape `{"error": "<message>"}`.

| Method | Path         | Description                                    | Success |
|--------|--------------|------------------------------------------------|---------|
| GET    | `/health`    | health check                                   | 200 `{"status":"ok"}` |
| GET    | `/books`     | list all books (`?author=` filter)             | 200 JSON array |
| POST   | `/books`     | create a book                                  | 201 + `Location: /books/{id}` |
| GET    | `/books/{id}`| fetch one book                                 | 200 |
| PUT    | `/books/{id}`| replace one book                               | 200 |
| DELETE | `/books/{id}`| delete one book                                | 204 (no body) |

Book representation:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}
```

`year` and `isbn` are `null` when not set. Unknown request paths return
404; a known path with an unsupported method returns 405 with an `Allow`
header.

### Examples

```sh
# health check
curl http://localhost:8080/health

# create
curl -X POST http://localhost:8080/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list / filter (case-insensitive exact author match; %20 or + for spaces)
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=Frank%20Herbert'

# fetch, update, delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE http://localhost:8080/books/1
```

### Validation rules

- `title` and `author` are **required**, must be strings, and must not be
  empty or whitespace-only (they are trimmed before storage).
- `year` is optional; if present it must be an integer (a JSON number or a
  digit string) — otherwise 400. `null` clears it.
- `isbn` is optional; if present it must be a string — `null`/absent/empty
  clears it.
- The request body must be a JSON object; malformed JSON returns 400 with
  the parse error.
- `PUT` replaces the whole record: optional fields omitted from the body
  are cleared (set to `null`). `title`/`author` remain required.
- The `?author=` filter is a case-insensitive exact match; an empty value
  (`?author=`) is ignored and lists everything.

## Tests

`make test` builds `bin/test_runner` and runs three suites (161 checks):

1. **JSON unit tests** (`tests/test_json.c`) — object/array/scalar parsing,
   string escapes including `\u` surrogate pairs, rejection of malformed
   input (trailing commas, leading zeros, lone surrogates, duplicate keys,
   excessive nesting), and encode/decode round-trips.
2. **Storage unit tests** (`tests/test_store.c`) — CRUD against a real
   SQLite file, optional-field handling, case-insensitive author filtering,
   not-found semantics, and persistence across close/reopen.
3. **API integration tests** (`tests/test_api.c`) — starts the real HTTP
   server in-process on an ephemeral port with a temporary database and
   drives it over real sockets: every route, status code, the `Location`
   header, validation failures, filtering, update-replace semantics,
   deletes, and routing errors.

## Project layout

```
src/json.[ch]    minimal JSON parser/serializer (recursive descent, UTF-8)
src/store.[ch]   SQLite storage layer (parameterized statements, thread-safe)
src/http.[ch]    minimal HTTP/1.1 server (thread-per-connection) + query parsing
src/api.[ch]     routing, request validation, JSON responses
src/main.c       server entry point (CLI options, signal handling)
tests/           test runner + JSON/store/HTTP integration suites
Makefile         build, test, run targets
```

## Design notes

- **Threading**: one thread per connection; the SQLite handle is opened in
  `SQLITE_OPEN_FULLMUTEX` (serialized) mode with a busy timeout, so
  concurrent requests are safe.
- **SQL injection**: all statements are prepared with bound parameters.
- **HTTP**: supports just enough HTTP/1.1 for a JSON API — request line,
  headers, `Content-Length` bodies, `Connection: close`. Chunked transfer
  encoding is not supported (send `Content-Length`; curl and browsers do
  this for normal requests).
- **Limits**: request headers ≤ 64 KiB, bodies ≤ 1 MiB (413 beyond that),
  10 s I/O timeouts per connection.
