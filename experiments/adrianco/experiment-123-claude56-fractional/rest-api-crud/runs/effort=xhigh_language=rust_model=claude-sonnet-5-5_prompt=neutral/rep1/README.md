# Books API

A small REST service for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite (via
[rusqlite](https://github.com/rusqlite/rusqlite) with a bundled SQLite, so no
system SQLite install is needed).

## Requirements

* Rust toolchain (edition 2024 — Rust 1.85 or newer) — <https://rustup.rs>
* A C compiler (needed once to build the bundled SQLite; Xcode CLT / `build-essential`)

## Setup and run

```sh
cargo run --release
```

The server creates the database file and schema on first start and listens on
`http://127.0.0.1:8080`. Stop it with Ctrl-C (it shuts down gracefully on
SIGINT/SIGTERM).

Configuration is via environment variables:

| Variable        | Default       | Meaning                                         |
|-----------------|---------------|-------------------------------------------------|
| `DATABASE_PATH` | `books.db`    | SQLite file to use (created if missing)         |
| `HOST`          | `127.0.0.1`   | Interface to bind (`0.0.0.0` for all interfaces)|
| `PORT`          | `8080`        | TCP port                                        |

```sh
PORT=3000 DATABASE_PATH=/var/lib/books/books.db cargo run --release
```

## Run the tests

```sh
cargo test
```

This runs 7 unit tests (input validation) and 15 integration tests that
exercise every endpoint against an in-memory SQLite database, including one
that starts a real TCP server and talks HTTP to it, and one that verifies data
survives reopening the database file.

## API

All request and response bodies are JSON. A book looks like:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593" }
```

| Field    | Type            | Rules                                                   |
|----------|-----------------|---------------------------------------------------------|
| `id`     | integer         | Assigned by the server; never reused after a delete     |
| `title`  | string          | **Required**, not blank, ≤ 500 chars (surrounding whitespace is trimmed) |
| `author` | string          | **Required**, not blank, ≤ 500 chars (trimmed)          |
| `year`   | integer or null | Optional, `0`–`9999`                                    |
| `isbn`   | string or null  | Optional, ≤ 32 chars (format is not enforced); blank → `null` |

Unknown fields in a request body are ignored.

### Endpoints

| Method & path      | Description                  | Success                                  |
|--------------------|------------------------------|------------------------------------------|
| `GET /health`      | Liveness + database check    | `200 {"status":"ok"}`                    |
| `POST /books`      | Create a book                | `201` + book, `Location: /books/{id}`    |
| `GET /books`       | List books (ordered by id)   | `200` + array; optional `?author=NAME`   |
| `GET /books/{id}`  | Get one book                 | `200` + book                             |
| `PUT /books/{id}`  | Replace a book               | `200` + updated book                     |
| `DELETE /books/{id}` | Delete a book              | `204` (no body)                          |

Notes:

* `?author=` is an **exact** match, **ASCII case-insensitive** (`?author=jane%20austen`
  matches `Jane Austen`). An unknown author gives `200 []`; a blank `?author=` is ignored.
* `PUT` is a **full replacement** and is validated exactly like `POST`:
  `title` and `author` must be present, and omitted optional fields (`year`,
  `isbn`) are reset to `null`.
* `GET /health` returns `503 {"status":"unavailable"}` if the database cannot be queried.

### Errors

Every error is JSON with an `error` message:

| Status | When                                                                                  |
|--------|---------------------------------------------------------------------------------------|
| `400`  | Malformed JSON, body not an object, non-positive/non-numeric `{id}`, or field validation failure |
| `404`  | Book id (or route) does not exist                                                     |
| `405`  | Route exists but not for that HTTP method                                             |
| `413`  | Request body larger than 64 KiB                                                       |
| `500`  | Unexpected server/database error (details are logged, not returned)                   |

Validation failures list every problem at once:

```json
{ "error": "validation failed", "details": ["title is required", "author is required"] }
```

### Examples

```sh
# create
curl -i -X POST localhost:8080/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list, and filter by author
curl localhost:8080/books
curl 'localhost:8080/books?author=Frank%20Herbert'

# get / update / delete
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -i -X DELETE localhost:8080/books/1

# health
curl localhost:8080/health
```

## Project layout

```
src/main.rs      process entry point: env config, listener, graceful shutdown
src/lib.rs       router construction (`app`)
src/handlers.rs  one function per endpoint
src/models.rs    Book types + request validation (with unit tests)
src/db.rs        SQLite access (schema, queries; runs on the blocking pool)
src/error.rs     ApiError -> JSON response mapping
tests/api.rs     integration tests
```

Design notes: a single SQLite connection (WAL mode, 5 s busy timeout) is shared
behind a mutex and used from `spawn_blocking`, so database I/O never blocks the
async runtime. All SQL uses bound parameters.
