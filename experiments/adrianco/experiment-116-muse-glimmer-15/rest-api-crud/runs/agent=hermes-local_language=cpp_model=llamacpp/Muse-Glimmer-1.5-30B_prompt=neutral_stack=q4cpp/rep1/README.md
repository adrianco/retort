# Book API (C++)

REST API for managing a book collection, built with C++17, Boost.Beast
(Boost.Asio HTTP server) and SQLite. JSON parsing/serialization is handled by
a small self-contained parser in `src/json.hpp` — no other third-party
libraries are required beyond Boost (header + `Boost::system`) and SQLite.

## Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/health` | Health check — `{"status":"ok"}` |
| `POST` | `/books` | Create a book. `title` and `author` required (non-empty strings); optional integer `year` and string `isbn`. Returns `201` with the created book. |
| `GET` | `/books` | List all books, ordered by id. Optional `?author=` filter (case-insensitive substring match). |
| `GET` | `/books/{id}` | Get a single book, or `404`. |
| `PUT` | `/books/{id}` | Replace a book (same validation as `POST`). Returns `200`, or `404` if it does not exist. |
| `DELETE` | `/books/{id}` | Delete a book. Returns `204` No Content, or `404`. |

Invalid JSON and missing/invalid `title`/`author`/`year`/`isbn` return
`400` with a JSON `{"error": "..."}` body. All responses are JSON
except `204` deletes.

Example:

```sh
curl -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Herbert'
```

## Setup and run

Prerequisites: a C++17 compiler, CMake >= 3.16, Boost (headers, `system`
component) and SQLite development files (`sqlite3` headers/library).

On macOS with Homebrew:

```sh
brew install cmake boost sqlite
```

Build and run:

```sh
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build
./build/book_api --host 127.0.0.1 --port 8080 --db books.db
```

`--host`, `--port` and `--db` are all optional (defaults shown above; the
`PORT` environment variable overrides `--port`). Data is stored in the
SQLite file given by `--db` and persists across restarts. Use `:memory:`
for an ephemeral database.

## Tests

```sh
cmake --build build --target book_api_tests
ctest --test-dir build --output-on-failure
# or directly:
./build/book_api_tests
```

The suite covers: JSON parsing/serialization round-trip, store CRUD and
author filtering, file-backed persistence, and a full HTTP integration test
against a live server (create, validation failures, list/filter, get, update,
delete, health check).
