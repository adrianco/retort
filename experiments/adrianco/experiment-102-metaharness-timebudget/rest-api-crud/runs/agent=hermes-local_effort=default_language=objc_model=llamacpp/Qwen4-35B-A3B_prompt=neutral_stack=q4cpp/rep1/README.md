# Book API (Objective-C)

A REST API service for managing a book collection, written in Objective-C
with no third-party dependencies: Foundation for JSON/model objects, the
SQLite C API for storage, and a small HTTP/1.1 server built directly on BSD
sockets + GCD.

## Requirements

- macOS with Xcode command-line tools (`clang`, Foundation, libsqlite3 —
  all part of the standard system toolchain; nothing to install).

## Build

```sh
make            # builds ./book-api (server) and ./book-api-tests (test suite)
make test       # builds and runs the test suite
make run        # builds and starts the server on port 8080
```

## Run

```sh
./book-api [--port N] [--db path]
```

- `--port N` — TCP port to listen on (default `8080`).
- `--db path` — SQLite database file (default `books.db`; `:memory:` also
  works).

The server prints `Book API listening on http://127.0.0.1:<port>` and shuts
down cleanly on Ctrl-C / SIGTERM.

## Endpoints

| Method | Path        | Description                                  | Success | Errors        |
|--------|-------------|----------------------------------------------|---------|---------------|
| GET    | `/health`   | Health check                                  | 200     | 405           |
| GET    | `/books`    | List all books (`?author=` filter supported)  | 200     | 405           |
| POST   | `/books`    | Create a book                                 | 201     | 400, 405      |
| GET    | `/books/{id}` | Fetch one book                              | 200     | 400, 404, 405 |
| PUT    | `/books/{id}` | Replace a book (full update)                | 200     | 400, 404, 405 |
| DELETE | `/books/{id}` | Delete a book                               | 204     | 400, 404, 405 |

Unknown paths return 404. Known paths with an unsupported method return 405
(with an `Allow` header). Non-numeric book ids return 400.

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

`year` and `isbn` are optional and serialize as `null` when absent.

### Validation rules

- `title` and `author` are **required**, must be strings, and must be
  non-empty after trimming whitespace.
- `year`, if present, must be an integer (a numeric string such as `"1937"`
  is also accepted); fractional or non-numeric values are rejected.
- `isbn`, if present, must be a non-empty string.
- Request bodies must be JSON objects; malformed or non-object bodies are
  rejected with 400.
- `PUT` is a full replacement: fields omitted from the body (other than the
  required `title`/`author`) are cleared to `null`.

### Author filter

`GET /books?author=<fragment>` matches authors **case-insensitively** by
substring. LIKE metacharacters (`%`, `_`) in the fragment are matched
literally. Example: `GET /books?author=Frank%20Herbert`.

### Errors

All error responses are JSON: `{"error": "<message>"}`.

## Examples

```sh
curl -s http://127.0.0.1:8080/health
# {"status":"ok"}

curl -s -X POST http://127.0.0.1:8080/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
# 201 Created, Location: /books/1

curl -s 'http://127.0.0.1:8080/books?author=herbert'
curl -s http://127.0.0.1:8080/books/1
curl -s -X PUT http://127.0.0.1:8080/books/1 -d '{"title":"Dune","author":"Frank Herbert"}'
curl -s -X DELETE http://127.0.0.1:8080/books/1   # 204 No Content
```

## Tests

`make test` runs `./book-api-tests` (151 checks, 6 suites):

1. **Store CRUD** — create/read/update/delete, id assignment, trimming,
   full-replacement semantics.
2. **Store validation** — every rejection rule above, with specific error
   codes, plus accepted optional-field shapes.
3. **Author filtering** — case-insensitivity, substring matching, and
   literal (non-wildcard) handling of `%` / `_`.
4. **File persistence** — data survives close/reopen of the database file.
5. **API routing** — every route, status code, and error body via synthetic
   requests (no sockets).
6. **HTTP integration** — the real server on an ephemeral port, driven over
   real sockets by an NSURLSession client: full CRUD lifecycle, filters with
   percent-encoded spaces, 204-with-empty-body, 404/405 discipline, and
   on-disk persistence.

The suite exits 0 on success, 1 on any failure.

## Project layout

```
Sources/
  Book.h/.m          model object + JSON serialization
  BookStore.h/.m     SQLite persistence + validation (thread-safe via NSLock)
  HTTPServer.h/.m    minimal HTTP/1.1 server (BSD sockets + GCD)
  BookAPI.h/.m       routing, JSON handling, HTTP status mapping
  main.m             CLI entry point (--port, --db)
Tests/
  Tests.m            unit + integration test suite
Makefile
```

## Design notes

- **No external dependencies.** The HTTP layer implements just enough
  HTTP/1.1 for a JSON REST API: request line, headers, Content-Length
  bodies, and percent-decoded query strings. Responses use
  `Connection: close`; each request gets a fresh connection.
- **Concurrency model.** Connections are accepted and handled on one serial
  GCD queue, which keeps SQLite access serialized; `BookStore` additionally
  guards its handle with an `NSLock` so it is safe to use from any thread.
  Sockets carry a 5-second receive/send timeout so a stalled client cannot
  pin the loop, and the accept loop polls in 200 ms ticks so shutdown is
  prompt.
- **Storage.** One `books` table (`id INTEGER PRIMARY KEY AUTOINCREMENT,
  title, author, year, isbn`), created on first use. All queries use
  prepared statements with bound parameters.
