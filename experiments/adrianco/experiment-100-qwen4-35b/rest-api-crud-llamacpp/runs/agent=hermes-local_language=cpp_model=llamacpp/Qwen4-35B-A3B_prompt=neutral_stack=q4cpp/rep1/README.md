# Book Collection REST API (C++)

A small REST service for managing a book collection, written in C++17.

- **HTTP layer:** [cpp-httplib](https://github.com/yhirose/cpp-httplib) (vendored, MIT)
- **JSON:** [nlohmann/json](https://github.com/nlohmann/json) (vendored, MIT)
- **Storage:** SQLite (system library)

## Requirements

- CMake >= 3.16
- A C++17 compiler (Clang or GCC)
- SQLite3 development files
  - macOS: ships with the system, or `brew install sqlite`
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
  - Fedora: `sudo dnf install sqlite-devel`

The two third-party headers are vendored under `third_party/`, so no network
access is needed to build.

## Build

```sh
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
```

This produces:

- `build/book_api` — the server executable
- `build/book_api_tests` — the test executable

## Run

```sh
./build/book_api [--port PORT] [--host HOST] [--db PATH]
```

| Option      | Default    | Description                     |
|-------------|------------|---------------------------------|
| `--port`    | `8080`     | TCP port to listen on           |
| `--host`    | `0.0.0.0`  | Interface to bind               |
| `--db`      | `books.db` | SQLite database file (created if missing) |

Example:

```sh
./build/book_api --port 8080 --db /tmp/books.db
```

The database schema is created automatically on first use.

## API

All request and response bodies are JSON. Error responses have the shape
`{"error": "<message>"}`.

### `GET /health`

Health check.

```sh
curl http://localhost:8080/health
# 200 {"status":"ok"}
```

### `POST /books`

Create a book. `title` and `author` are required (non-empty strings); `year`
(must be an integer) and `isbn` (string) are optional.

```sh
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
```

Returns `201 Created` with the stored book (including its generated `id`) and a
`Location: /books/{id}` header. Returns `400` for invalid/missing fields or a
malformed body.

### `GET /books`

List all books ordered by id. Optional query parameter `author` filters to
books whose author contains the value (case-insensitive substring match;
`%`/`_` in the filter are treated literally).

```sh
curl 'http://localhost:8080/books'
curl 'http://localhost:8080/books?author=herbert'
```

Returns `200` with a JSON array (possibly empty).

### `GET /books/{id}`

Fetch one book. Returns `200` with the book, `404` if it does not exist, or
`400` if the id is not a positive integer.

### `PUT /books/{id}`

Replace a book. Same validation rules as `POST`: `title` and `author` are
required; omitted `year`/`isbn` are reset to null. Returns `200` with the
updated book, `404` if the id does not exist, `400` on invalid input (the
stored book is left untouched in that case).

```sh
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
```

### `DELETE /books/{id}`

Delete a book. Returns `204 No Content` on success, `404` if the id does not
exist.

## Tests

The test suite contains repository unit tests (SQLite layer) and HTTP
integration tests that boot the real server on an ephemeral port against a
temporary database for each test case.

```sh
ctest --test-dir build --output-on-failure
# or directly:
./build/book_api_tests
```

Expected output ends with `N/N tests passed` and exit code 0.

## Project layout

```
src/
  book.h          Book struct
  book_repo.h/.cpp  SQLite repository (thread-safe, prepared statements)
  server.h/.cpp    HTTP routes, JSON parsing/validation (cpp-httplib + nlohmann/json)
  main.cpp         CLI entry point
tests/
  test_support.h    Tiny test harness + in-process server fixture
  test_main.cpp     Test runner
  test_book_repo.cpp  Repository unit tests
  test_book_api.cpp   End-to-end HTTP tests
third_party/      Vendored single-header dependencies (MIT)
```

## Design notes

- The repository owns one SQLite connection guarded by a mutex, which makes it
  safe to share across cpp-httplib's worker threads.
- All SQL goes through prepared statements; user input is never concatenated
  into SQL. LIKE filters escape `%` and `_` so wildcards are literal.
- Validation rejects non-object JSON bodies, non-string `title`/`author`/`isbn`,
  non-integer `year`, and whitespace-only required fields.