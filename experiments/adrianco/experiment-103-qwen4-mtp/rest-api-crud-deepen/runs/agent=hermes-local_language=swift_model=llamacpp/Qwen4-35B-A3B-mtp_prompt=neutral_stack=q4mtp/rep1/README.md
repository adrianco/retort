# Book API

A REST API service for managing a book collection, written in **Swift with zero
external dependencies**. The HTTP/1.1 server is implemented directly on POSIX
sockets, and data is stored in **SQLite** via the system `SQLite3` module that
ships with macOS — so `swift build` works offline with no package fetching.

## Requirements

- macOS with Xcode command line tools (Swift 5.9+; developed and tested with Swift 6.4)
- SQLite3 (bundled with macOS; used through the SDK's `SQLite3` module)

## Build

```sh
swift build -c release
```

## Run

```sh
.build/release/BookAPI
```

The server listens on port **8080** by default and stores data in `./books.db`
(created on first run). Configuration, in order of precedence:

| Setting | CLI argument | Environment variable | Default |
| --- | --- | --- | --- |
| Port | 1st argument | `PORT` | `8080` |
| Database path | 2nd argument | `BOOKS_DB` | `./books.db` |

Examples:

```sh
PORT=9090 .build/release/BookAPI
.build/release/BookAPI 9090 /tmp/books.db
swift run                      # debug build, same defaults
```

The socket is IPv6 dual-stack (also accepts IPv4 clients), falling back to a
plain IPv4 socket if IPv6 is unavailable.

## API

All responses are JSON. Error responses have the shape `{"error": "message"}`.

Book object shape:

```json
{
  "id": 1,
  "title": "The Left Hand of Darkness",
  "author": "Ursula K. Le Guin",
  "year": 1969,
  "isbn": "978-0441478125"
}
```

`year` and `isbn` are optional on input and are returned as `null` when unset.

| Method | Path | Description | Success | Errors |
| --- | --- | --- | --- | --- |
| GET | `/health` | Health check | `200` `{"status":"ok"}` | |
| POST | `/books` | Create a book | `201` + `Location` header + book | `400` invalid body |
| GET | `/books` | List all books (JSON array) | `200` | |
| GET | `/books/{id}` | Get one book | `200` book | `404` |
| PUT | `/books/{id}` | Update a book (merge) | `200` updated book | `400`, `404` |
| DELETE | `/books/{id}` | Delete a book | `204` (no body) | `404` |

### Validation rules

- `title` and `author` are **required** on create and must be non-empty strings.
- `year` must be an integer (a numeric string is also accepted) when provided.
- `isbn` must be a string when provided.
- `PUT` uses merge semantics: only fields present in the request body are
  changed; `year`/`isbn` can be cleared by sending `null`. Required fields
  cannot be blanked out.
- Unknown paths return `404`; known paths with unsupported methods return
  `405` with an `Allow` header.

### Filtering

`GET /books?author=<text>` filters by author using a **case-insensitive
substring** match (e.g. `?author=tolkien` matches "J. R. R. Tolkien").
An empty `author` parameter means "no filter".

### Examples

```sh
# Health check
curl -i http://localhost:8080/health

# Create a book
curl -i -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Solaris","author":"Stanisław Lem","year":1961,"isbn":"978-0575077072"}'

# List all / filter by author
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=lem'

# Get / update / delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"year":1962}'
curl -i -X DELETE http://localhost:8080/books/1
```

## Tests

```sh
swift test
```

- `Tests/BookAPITests/BookStoreTests.swift` — unit tests for the SQLite layer
  (CRUD, author filtering, merge updates, null clearing, persistence across
  reopens).
- `Tests/BookAPITests/HTTPIntegrationTests.swift` — end-to-end tests that boot
  the real server on an ephemeral port against a temporary database and drive
  it with `URLSession`: all endpoints, status codes, the `Location` header,
  validation errors, the author filter (including percent-encoded queries),
  UTF-8 round-trips, and 404/405 routing.

## Project structure

```
Package.swift
Sources/BookAPI/
  main.swift          # entry point: config, wiring, run loop
  HTTPServer.swift    # POSIX-socket HTTP/1.1 server + request parsing
  BookAPIApp.swift    # routing, validation, JSON response mapping
  BookStore.swift     # SQLite persistence (prepared statements, FULLMUTEX)
Tests/BookAPITests/
  BookStoreTests.swift
  HTTPIntegrationTests.swift
```

## Design notes

- **No dependencies.** HTTP parsing/serving and SQLite access are implemented
  against system APIs only, so the package builds and tests offline.
- **Concurrency.** The listener polls with a 200 ms tick (so shutdown is
  prompt); each connection is handled on a concurrent dispatch queue. The
  SQLite connection is opened with `SQLITE_OPEN_FULLMUTEX` and all statements
  use bound parameters.
- **Robustness.** `SIGPIPE` is ignored, sockets get read/write timeouts,
  request sizes are capped (1 MiB body, 64 KiB headers), and every response
  closes the connection (`Connection: close`).