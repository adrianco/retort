# Book Collection API

A small REST service for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and an embedded SQLite database
(via [rusqlite](https://github.com/rusqlite/rusqlite)).

## Requirements

- A recent stable Rust toolchain (edition 2024 needs 1.85 or newer; tested with 1.100), installed with [rustup](https://rustup.rs) or your package manager
- A C compiler (SQLite is compiled from source by the `bundled` feature, so you
  don't need a system SQLite)

## Build and run

```sh
cargo run --release
```

The server listens on `http://127.0.0.1:3000` and stores data in `./books.db`,
creating the file and schema on first start. Stop it with Ctrl+C or SIGTERM,
and it shuts down cleanly.

Configuration is through environment variables:

| Variable        | Default           | Description                                     |
|-----------------|-------------------|-------------------------------------------------|
| `HOST`          | `127.0.0.1`       | Interface to bind (use `0.0.0.0` in containers) |
| `PORT`          | `3000`            | TCP port                                        |
| `DATABASE_PATH` | `books.db`        | SQLite database file                            |
| `RUST_LOG`      | `book_api=info,tower_http=info` | Log filter ([syntax](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html)) |

```sh
PORT=8080 DATABASE_PATH=/tmp/library.db cargo run --release
```

## Tests

```sh
cargo test
```

- **Unit tests** (`src/validation.rs`, `src/db.rs`) cover input validation
  rules and the SQLite repository: CRUD, author filtering, LIKE-wildcard
  escaping, partial updates, and ids not being reused.
- **Integration tests** (`tests/api.rs`) send HTTP requests through the full
  axum router: every endpoint, status codes, headers, validation errors,
  malformed JSON, 404/405 handling, and persistence across restarts with a
  file-backed database.

## API

All request and response bodies are JSON. A book looks like this:

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0-441-01359-3",
  "created_at": "2026-12-23T21:33:00.123Z",
  "updated_at": "2026-12-23T21:33:00.123Z"
}
```

| Method   | Path           | Success                       | Errors           |
|----------|----------------|-------------------------------|------------------|
| `GET`    | `/health`      | `200` `{"status":"ok","database":"ok"}` | `503` if the database is unreachable |
| `POST`   | `/books`       | `201` + book + `Location` header | `400`         |
| `GET`    | `/books`       | `200` + array of books        | `400`            |
| `GET`    | `/books/{id}`  | `200` + book                  | `400`, `404`     |
| `PUT`    | `/books/{id}`  | `200` + updated book          | `400`, `404`     |
| `DELETE` | `/books/{id}`  | `204` (empty body)            | `400`, `404`     |

`PATCH /books/{id}` works the same way as `PUT`. Unknown paths return `404`
and unsupported methods return `405`, both with JSON bodies.

### Fields and validation

| Field    | Type    | Rules                                                                 |
|----------|---------|-----------------------------------------------------------------------|
| `title`  | string  | **Required.** Leading and trailing whitespace is trimmed; must not be empty; at most 500 characters. |
| `author` | string  | **Required.** Leading and trailing whitespace is trimmed; must not be empty; at most 255 characters. |
| `year`   | integer | Optional / nullable. From -9999 (BCE) to next year.                   |
| `isbn`   | string  | Optional / nullable. ISBN-10 or ISBN-13: 10 or 13 digits (ISBN-10 may end in `X`), optionally separated by hyphens or spaces. Only the format is checked, not the check digit. Stored as given. An empty string is treated as `null`. |

`id`, `created_at` and `updated_at` are set by the server. If you send them,
they are ignored, as are any unknown fields.

### Listing and filtering

`GET /books` returns every book, ordered by `id`. Add `?author=` to keep only
books whose author **contains** the value, ignoring case (case folding applies
to ASCII letters only, which is how SQLite's `LIKE` works). So `?author=austen`
matches "Jane Austen". `%` and `_` are matched literally. An empty `author=`
is the same as no filter.

### Updating

`PUT /books/{id}` changes only the fields in the body; fields you leave out
keep their current values. Sending the full book therefore replaces it, and
sending `{"year": 1966}` changes just the year. To clear `year` or `isbn`, set
it to `null`. `title` and `author` can't be cleared. A body with none of the
four fields is rejected with `400`.

### Errors

Errors always come back as JSON with an `error` message. Validation failures
also include a `details` array that lists every invalid field:

```json
{
  "error": "validation failed",
  "details": [
    { "field": "title",  "message": "title is required" },
    { "field": "year",   "message": "year must be an integer" }
  ]
}
```

Other errors look like `{"error": "book 42 not found"}`,
`{"error": "request body is not valid JSON: ..."}`, or
`{"error": "invalid book id 'abc': must be an integer"}`.

### Example session

```sh
# Create
curl -i -X POST localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-441-01359-3"}'

# List all / filter by author
curl localhost:3000/books
curl 'localhost:3000/books?author=herbert'

# Read one
curl localhost:3000/books/1

# Update (full or partial)
curl -X PUT localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","year":1969}'

# Delete
curl -i -X DELETE localhost:3000/books/1

# Health
curl localhost:3000/health
```

## Project layout

```
src/
  main.rs        entry point: config from env, logging, server, graceful shutdown
  lib.rs         router construction (`app`) and shared state
  handlers.rs    HTTP handlers; database calls run on the blocking thread pool
  validation.rs  request body parsing and field validation
  db.rs          SQLite schema and queries
  models.rs      Book / NewBook / BookPatch types
  error.rs       ApiError and its JSON rendering
tests/
  api.rs         HTTP-level integration tests
```

## Design notes

- **Storage**: one SQLite connection behind a mutex, in WAL mode with a busy
  timeout. Queries run in `spawn_blocking` so disk I/O never stalls the async
  runtime. `AUTOINCREMENT` makes sure a deleted book's id is never reused.
- **Atomic updates**: a partial update is a single `UPDATE ... RETURNING`
  statement rather than a read followed by a write, so two concurrent updates
  can't lose each other's changes.
- **Validation**: request bodies are parsed into generic JSON and checked
  field by field. This reports all problems in one response and tells a
  missing field apart from an explicit `null`.
