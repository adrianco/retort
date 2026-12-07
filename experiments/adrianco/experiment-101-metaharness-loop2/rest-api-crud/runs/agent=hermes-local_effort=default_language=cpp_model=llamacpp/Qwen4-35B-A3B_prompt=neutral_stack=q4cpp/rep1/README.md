# book-api

A REST API service for managing a book collection, written in C++17.

- **HTTP server:** [Boost.Beast](https://www.boost.org/doc/libs/release/libs/beast/doc/html/index.html) / Boost.Asio (one thread per connection, keep-alive supported)
- **Storage:** SQLite via the sqlite3 C API (single mutex-protected connection, prepared statements)
- **JSON:** small self-contained parser/serializer (`src/json.hpp`) — no third-party JSON dependency
- **Tests:** dependency-free harness with unit tests (JSON, storage) and end-to-end HTTP integration tests

## Requirements

- CMake ≥ 3.16
- A C++17 compiler (Clang or GCC)
- Boost headers (≥ 1.70 recommended; only the header-only Beast/Asio parts are used)
- SQLite3 (header + library)
- POSIX threads

On macOS with Homebrew: `brew install boost sqlite3` (CMake and a compiler ship with Xcode command line tools).

## Build

```sh
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
```

This produces:

- `build/bookapi_server` — the server executable
- `build/bookapi_tests` — the test executable

If Boost or SQLite live in non-standard locations, point CMake at them:

```sh
cmake -S . -B build \
  -DBOOKAPI_BOOST_INCLUDE_DIR=/path/to/boost/include \
  -DSQLITE3_INCLUDE_DIR=/path/to/sqlite/include \
  -DSQLITE3_LIBRARY=/path/to/libsqlite3.dylib
```

## Run

```sh
./build/bookapi_server            # listens on :8080, database file "books.db"
./build/bookapi_server 9090       # explicit port
./build/bookapi_server 9090 /tmp/mybooks.db   # explicit port and database path
PORT=9090 DB_PATH=/tmp/b.db ./build/bookapi_server   # or via environment
```

The server shuts down cleanly on SIGINT/SIGTERM (Ctrl-C).

## Test

```sh
ctest --test-dir build --output-on-failure
# or directly:
./build/bookapi_tests
```

The suite covers:

- **JSON unit tests** — parsing (all types, escapes, surrogate pairs, numbers), error cases (trailing garbage, bad literals, leading zeros, depth limit), serialization round-trips, control-character escaping, number formatting.
- **Storage unit tests** — CRUD, optional fields, author filtering, ordering, persistence across reopen, concurrent writers, error on invalid path.
- **HTTP integration tests** — the real server is started on an ephemeral port with a temporary SQLite file, then every endpoint is exercised over TCP: health check, create (201 + Location), validation errors (400), listing with `?author=` filter, get-one (200/404/400), update (full and partial merge), delete (204/404), routing errors (404/405), keep-alive connection reuse, and Unicode round-trips.

## API

All request/response bodies are JSON. Errors are returned as `{"error": "<message>"}`.

| Method | Path          | Description                                    | Success |
|--------|---------------|------------------------------------------------|---------|
| GET    | `/health`     | Health check                                   | 200 `{"status":"ok"}` |
| POST   | `/books`      | Create a book                                  | 201 + `Location: /books/{id}` |
| GET    | `/books`      | List all books (`?author=<name>` to filter)    | 200 (JSON array) |
| GET    | `/books/{id}` | Get one book                                   | 200 |
| PUT    | `/books/{id}` | Update a book (partial merge)                  | 200 |
| DELETE | `/books/{id}` | Delete a book                                  | 204 |

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

- `title` and `author` are **required** on create (non-empty strings after trimming).
- `year` (integer) and `isbn` (string) are optional; they are omitted from responses when not set.
- `PUT` merges: only the fields present in the request body are changed (at least one of `title`, `author`, `year`, `isbn` must be provided). Omitted fields keep their current values.

### Examples

```sh
# Health
curl -i http://localhost:8080/health

# Create
curl -i -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List all / filter by author
curl http://localhost:8080/books
curl 'http://localhost:8080/books?author=Frank%20Herbert'

# Get / update / delete
curl http://localhost:8080/books/1
curl -X PUT http://localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"year":1966}'
curl -i -X DELETE http://localhost:8080/books/1
```

### Status codes

- `200` OK, `201` Created, `204` No Content
- `400` Bad Request — malformed JSON, missing/invalid `title`/`author`, wrong types, invalid id
- `404` Not Found — unknown book id or unknown route
- `405` Method Not Allowed — known route, wrong method (includes `Allow` header)
- `500` Internal Server Error — database failure

## Project layout

```
CMakeLists.txt          build configuration
src/json.hpp|cpp        minimal JSON value/parser/serializer
src/store.hpp|cpp       SQLite-backed book storage (thread-safe)
src/server.hpp|cpp      Beast-based HTTP server + request routing/validation
src/main.cpp            executable entry point (port/db from argv or env)
tests/                  test harness + JSON, storage, and HTTP integration tests
```

## Design notes

- **Threading model:** the accept loop runs on a dedicated thread; each connection is served by its own thread doing synchronous Beast reads/writes. This keeps the code simple and is ample for a book-collection service. `stop()` force-closes active sockets so shutdown never hangs on idle keep-alive connections.
- **SQLite concurrency:** one connection guarded by a mutex; WAL is not required at this scale. Writes from multiple request threads are serialized by the store.
- **Body size limit:** request bodies are capped at 1 MiB.
- **Validation:** `title`/`author` must be non-empty strings after trimming; `year` must be an integer; unknown JSON fields are ignored.