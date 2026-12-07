# Book API — C++ REST Service

A small REST service for managing a book collection, built in C++17.

- **HTTP server:** [cpp-httplib](https://github.com/yhirose/cpp-httplib) 0.18.5 (vendored)
- **JSON:** [nlohmann/json](https://github.com/nlohmann/json) 3.11.3 (vendored)
- **Storage:** SQLite via the system library (WAL mode, mutex-serialized handle)
- **Tests:** [doctest](https://github.com/doctest/doctest) 2.4.11 (vendored) + CTest

All third-party headers live in `third_party/`, so the only system
requirements are a C++17 compiler, CMake, and SQLite.

## Requirements

- CMake >= 3.16
- A C++17 compiler (Apple Clang, GCC, or Clang)
- SQLite:
  - macOS: ships with the SDK / Command Line Tools — nothing to install
  - Linux: `apt install libsqlite3-dev` (Debian/Ubuntu) or `dnf install sqlite-devel` (Fedora)

## Build

```sh
cmake -S . -B build
cmake --build build
```

This produces `build/book_server` (the service) and `build/test_bookapi`
(the test suite).

## Run

```sh
./build/book_server [--host 127.0.0.1] [--port 8080] [--db books.db]
```

Defaults are shown. The SQLite database (plus `-wal`/`-shm` sidecar files)
is created on first run; delete them to start fresh. The server listens
until interrupted (Ctrl-C).

Quick smoke test:

```sh
curl -s localhost:8080/health
# {"status":"ok"}

curl -s -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
# 201 Created, Location: /books/1

curl -s 'localhost:8080/books?author=Frank%20Herbert'
curl -s localhost:8080/books/1
curl -s -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' -d '{"year":1965,"isbn":null}'
curl -s -i -X DELETE localhost:8080/books/1   # 204 No Content
```

## Test

```sh
ctest --test-dir build --output-on-failure
# or run the suite directly:
./build/test_bookapi
```

The suite covers three layers:

- `tests/test_store.cpp` — SQLite store unit tests (CRUD, NULL handling,
  partial updates, case-insensitive author filter, error paths)
- `tests/test_api.cpp` — API-layer tests (validation, status codes,
  Location header, partial-update semantics) against an in-process store
- `tests/test_integration.cpp` — end-to-end HTTP tests against a real
  server on an ephemeral port (full CRUD lifecycle, filters, 400/404/405
  responses, concurrent writes)

## Endpoints

| Method | Path        | Description                                    | Success |
|--------|-------------|------------------------------------------------|---------|
| GET    | `/health`   | Health check                                   | 200 `{"status":"ok"}` |
| POST   | `/books`    | Create a book                                  | 201 + `Location: /books/{id}` + book JSON |
| GET    | `/books`    | List all books; optional `?author=` filter     | 200 JSON array |
| GET    | `/books/{id}` | Get one book                                 | 200 book JSON |
| PUT    | `/books/{id}` | Update a book (partial)                      | 200 updated book JSON |
| DELETE | `/books/{id}` | Delete a book                                | 204 No Content |

Book JSON shape (`year`/`isbn` are explicit `null` when unset):

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}
```

### Request bodies

- **POST /books** — `title` (string, required) and `author` (string,
  required) must be present and non-empty after trimming. `year` accepts a
  JSON integer or a numeric string; `isbn` accepts a string or a number
  (numbers are stored in their printed form). Unknown fields are ignored.
  Explicit `null` for `year`/`isbn` means "unset".
- **PUT /books/{id}** — partial update: only fields present in the body are
  changed. An explicit `null` for `year`/`isbn` clears them; `null` (or an
  empty string) for `title`/`author` is rejected with 400, since those are
  required. An empty object `{}` is a no-op.

### Errors

All errors are JSON: `{"error": "<message>"}`.

| Status | Meaning |
|--------|---------|
| 400    | Validation failure (missing/empty title or author, bad year/isbn, non-numeric id, malformed JSON) |
| 404    | Book or resource not found |
| 405    | Method not allowed for the path |
| 500    | Unexpected storage failure |

The `?author=` filter is a case-insensitive **exact** match on the author
name (not a substring search); an empty value (`?author=`) means "no
filter".

## Project layout

```
include/bookapi/   public headers (Store, Api, BookServer)
src/               implementations + server main()
tests/             doctest suites (store, api, integration)
third_party/       vendored cpp-httplib, nlohmann/json, doctest
```

## Design notes

- `Store` wraps a single SQLite handle serialized with a mutex (WAL journal
  + `busy_timeout`), so it is safe to share across httplib's handler
  threads. All statements go through prepared statements (RAII).
- Validation lives in the API layer; the schema additionally enforces
  `NOT NULL` on `title`/`author`.
- `BookServer` owns the `Store`, `Api`, and `httplib::Server` via
  `unique_ptr`, declared in that order, so the objects captured by route
  handlers always outlive the server itself.