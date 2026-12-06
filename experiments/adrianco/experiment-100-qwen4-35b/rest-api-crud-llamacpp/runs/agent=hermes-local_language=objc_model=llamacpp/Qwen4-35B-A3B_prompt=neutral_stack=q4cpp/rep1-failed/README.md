# Book API

A REST API for managing a book collection, written in Objective-C. It uses
only the system toolchain on macOS: Foundation for JSON/HTTP plumbing, BSD
sockets + libdispatch for the HTTP server, and SQLite (via the system
`libsqlite3`) for storage. No third-party dependencies.

## Requirements

- macOS with Xcode command line tools (`clang`, macOS SDK)
- `libsqlite3` (shipped with macOS)

## Build

```sh
make          # builds ./bookapi
```

## Run

```sh
./bookapi                       # listens on 127.0.0.1:8080, stores data in ./books.db
PORT=9090 ./bookapi             # custom port (0 = ephemeral)
HOST=0.0.0.0 ./bookapi          # custom bind address
BOOKS_DB=/tmp/books.db ./bookapi  # custom database file
```

Stop with Ctrl-C.

## Test

```sh
make test
```

This builds `run_tests`, which boots the real HTTP server in-process on an
ephemeral port against a temporary SQLite database and exercises every
endpoint over the wire (plus direct `BookStore` unit tests). It exits non-zero
if any test fails.

## Endpoints

All responses are JSON (`Content-Type: application/json`) except `204 No
Content`. Error responses have the shape `{"error": "<message>"}`.

| Method | Path        | Description                       | Success |
|--------|-------------|-----------------------------------|---------|
| GET    | `/health`   | Health check                      | 200 `{"status":"ok"}` |
| POST   | `/books`    | Create a book                     | 201 + `Location` header |
| GET    | `/books`    | List all books (`?author=` filter)| 200 array |
| GET    | `/books/:id`| Get one book                      | 200 |
| PUT    | `/books/:id`| Update a book (merge semantics)   | 200 |
| DELETE | `/books/:id`| Delete a book                     | 204 |

Unknown paths return 404; known paths with the wrong method return 405.

### Book representation

```json
{
  "id": 1,
  "title": "The Pragmatic Programmer",
  "author": "Andrew Hunt",
  "year": 1999,
  "isbn": "978-0201616224"
}
```

`year` and `isbn` are optional and may be `null`.

### Validation

- `title` and `author` are required on create and must be non-empty strings.
- `year` must be a number; `isbn` must be a string (when present).
- Invalid payloads, malformed JSON, and non-object bodies get 400.
- Non-numeric or non-positive book ids get 400; unknown ids get 404.

### Examples

```sh
# Health
curl http://127.0.0.1:8080/health

# Create
curl -i -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013591"}'

# List, and filter by author (case-insensitive substring)
curl http://127.0.0.1:8080/books
curl 'http://127.0.0.1:8080/books?author=herbert'

# Get / update / delete
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' -d '{"year":1966}'
curl -X DELETE http://127.0.0.1:8080/books/1
```

`PUT` uses merge semantics: fields present in the body replace the stored
value, absent fields keep their current value, and an explicit `null` clears
`year`/`isbn` (`title`/`author` may not be nulled).

## Project layout

| File             | Purpose                                              |
|------------------|------------------------------------------------------|
| `main.m`         | Entry point: config, wiring, run loop                |
| `HTTPServer.h/m` | Minimal HTTP/1.1 server (sockets + libdispatch)      |
| `BookAPI.h/m`    | Routes, validation, JSON request/response handling   |
| `BookStore.h/m`  | Thread-safe SQLite persistence layer                 |
| `tests/run_tests.m` | Integration + unit test suite                     |

## Notes

- The server closes each connection after responding (`Connection: close`);
  there is no keep-alive or chunked encoding.
- Request bodies are capped at 1 MiB; header sections at 64 KiB.
- The SQLite layer serializes access with a lock, so concurrent requests are
  safe; the database file is created automatically on first run.