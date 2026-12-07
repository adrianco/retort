# Book Collection REST API (C++)

A REST API service for managing a book collection, implemented in C++17.

- **HTTP server:** [cpp-httplib](https://github.com/yhirose/cpp-httplib) v0.18.5 (vendored, single header)
- **JSON:** [nlohmann/json](https://github.com/nlohmann/json) v3.11.3 (vendored, single header)
- **Storage:** SQLite (system library)
- **Build:** CMake (>= 3.16)
- **Tests:** [doctest](https://github.com/doctest/doctest) v2.4.11 (vendored, single header)

All third-party headers live in `third_party/`, so no package downloads are
needed to build — only a C++17 compiler, CMake, and the SQLite development
files.

## Requirements

- C++17 compiler (Apple Clang or GCC)
- CMake >= 3.16
- SQLite development files:
  - **macOS:** provided by the system/Command Line Tools SDK (nothing to install)
  - **Debian/Ubuntu:** `sudo apt install libsqlite3-dev`
  - **Fedora/RHEL:** `sudo dnf install sqlite-devel`

## Build

```bash
cmake -B build -DCMAKE_BUILD_TYPE=RelWithDebInfo
cmake --build build -j
```

This produces:

- `build/book_server` — the API server
- `build/test_bookapi` — the test binary

## Run

```bash
./build/book_server                       # listens on 0.0.0.0:8080, db file books.db
./build/book_server --port 3000 --db /tmp/books.db
./build/book_server --help                # all options
```

Options: `--host/-H` (default `0.0.0.0`), `--port/-p` (default `8080`),
`--db/-d` (default `books.db`). The SQLite file (and its schema) is created
automatically on first run.

## Test

```bash
ctest --test-dir build --output-on-failure
# or run the binary directly for verbose doctest output:
./build/test_bookapi
```

The suite contains 18 test cases / ~216 assertions:

- `tests/test_store.cpp` — unit tests for the SQLite storage layer
  (CRUD, ordering, author filtering, field clearing, persistence across
  reopens, validation).
- `tests/test_api.cpp` — end-to-end HTTP integration tests. Each case starts
  the real server on an ephemeral port with a fresh temporary database and
  drives it with httplib's client (status codes, headers, JSON bodies,
  validation, filtering, error shapes).

A curl-based manual smoke test is also available:

```bash
bash smoke_test.sh
```

## API

All responses are JSON (`Content-Type: application/json`). Errors have the
shape `{"error": "<message>"}`.

A book is represented as:

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441172719"
}
```

`year` and `isbn` are optional and serialize as `null` when unset.

### `GET /health`

Health check. Returns `200` with `{"status": "ok"}`.

### `POST /books`

Creates a book. `title` and `author` are **required** (non-empty strings);
`year` (integer) and `isbn` (string) are optional.

```bash
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441172719"}'
```

- `201 Created` — the created book, plus a `Location: /books/{id}` header
- `400 Bad Request` — invalid/missing JSON, missing or empty title/author,
  wrong field types
- `500` — database failure

Lenient encodings are accepted and normalized: a numeric string for `year`
(e.g. `"1965"`) is parsed as an integer, and a numeric `isbn` is stringified.

### `GET /books`

Lists all books as a JSON array ordered by id.

Optional query filter `?author=` — matches the author exactly,
case-insensitively (e.g. `GET /books?author=Frank%20Herbert`). An empty
`author` parameter is treated as "no filter".

- `200 OK` — JSON array of books (possibly empty)

### `GET /books/{id}`

- `200 OK` — the book
- `400 Bad Request` — id is not an integer
- `404 Not Found` — no such book

### `PUT /books/{id}`

Updates a book. Supports **partial updates**: only the fields present in the
body are changed. `title`/`author` must be non-empty strings when provided
(they cannot be cleared). An explicit JSON `null` for `year`/`isbn` clears
that field.

```bash
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"year": 1966, "isbn": null}'
```

- `200 OK` — the updated book
- `400 Bad Request` — invalid JSON, empty update `{}`, null/empty title or
  author, wrong types, malformed id
- `404 Not Found` — no such book

### `DELETE /books/{id}`

- `204 No Content` — the book was deleted
- `400 Bad Request` — id is not an integer
- `404 Not Found` — no such book

### Other

- Unmatched routes return `404` with a JSON error body.
- Known paths with an unsupported method (e.g. `POST /books/1`) return `405`
  with a JSON error body.

## Project layout

```
CMakeLists.txt          Build definition
include/book_api/       Public headers (book.hpp, store.hpp, api.hpp)
src/store.cpp           SQLite storage layer (thread-safe, prepared statements)
src/api.cpp             HTTP routes, request validation, JSON handling
src/main.cpp            Server entry point (host/port/db options)
tests/                  doctest unit + HTTP integration tests
third_party/            Vendored single-header dependencies
smoke_test.sh           Manual curl-based smoke test
```

## Design notes

- **Thread safety:** the server handles requests on multiple threads; the
  `Store` serializes all database access with a mutex (the SQLite connection
  is additionally opened in serialized mode with a busy timeout).
- **Validation** happens at the API layer (clear `400` responses with a
  message); the database schema additionally enforces `NOT NULL` on
  title/author.
- **IDs** are SQLite `INTEGER PRIMARY KEY AUTOINCREMENT` values exposed as
  JSON integers.