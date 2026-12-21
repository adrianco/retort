# Book API

REST API for managing a book collection, written in C++17. Persistence is
SQLite; the HTTP layer is cpp-httplib with nlohmann/json (both vendored
single-header libraries in `third_party/`).

## Requirements

- C++17 compiler (Clang or GCC)
- CMake >= 3.16
- SQLite development files: the macOS SDK ships them; on Linux install
  `libsqlite3-dev` (Debian/Ubuntu) or `sqlite-devel` (Fedora/RHEL).

## Build and run

    cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
    cmake --build build -j4
    ./build/book_server

The server listens on `http://0.0.0.0:8080` by default and stores data in
`./books.db`. Override with environment variables:

    BOOK_API_HOST=127.0.0.1 BOOK_API_PORT=3000 BOOK_API_DB=./data/books.db ./build/book_server

## Tests

    ctest --test-dir build --output-on-failure

Five doctest cases cover the SQLite store (CRUD, author filtering,
persistence across reopen) and HTTP integration (health check, full CRUD
flow, validation and error statuses), using ephemeral ports and temp DBs.

## API

Book JSON shape (`year` and `isbn` are `null` when unset):

    {"id": 1, "title": "Dune", "author": "Frank Herbert",
     "year": 1965, "isbn": "0441172717"}

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check: `{"status":"ok"}` |
| POST | `/books` | Create a book. `title` and `author` are required non-empty strings; `year` (integer) and `isbn` (string) are optional. Returns `201` with a `Location: /books/{id}` header. |
| GET | `/books` | List all books. Optional `?author=` filter: case-insensitive exact match; an empty value means no filter. |
| GET | `/books/{id}` | Get one book, or `404`. |
| PUT | `/books/{id}` | Partial update. Only the fields present are changed; an explicit `null` for `year`/`isbn` clears that field, while `null` for `title`/`author` is rejected with `400`. |
| DELETE | `/books/{id}` | Delete a book. Returns `204` with an empty body, or `404`. |

Errors return a JSON body `{"error": "message"}` with `400` (invalid JSON,
missing/invalid fields), `404` (unknown id/path), `405` (wrong method on a
known path), or `500` (internal error).

Example:

    curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
    curl 'localhost:8080/books?author=Frank%20Herbert'
    curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
      -d '{"year":1966}'
    curl -X DELETE localhost:8080/books/1

## Layout

    include/book_api.hpp   Book, Store, and create_server declarations
    src/store.cpp          SQLite store (mutex-serialized, RAII statements)
    src/server.cpp         HTTP handlers and input validation
    src/main.cpp           Entry point / env configuration
    tests/test_bookapi.cpp doctest unit + HTTP integration tests
    third_party/           httplib.h, nlohmann/json.hpp, doctest.h (vendored)
