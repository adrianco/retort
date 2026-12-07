# Books API

A small REST service for managing a book collection. Written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite (bundled via `rusqlite`, so no
system SQLite is required).

## Requirements

- Rust toolchain (stable, 2021 edition or later) — install via <https://rustup.rs>

## Setup

```sh
cargo build
```

## Run

```sh
cargo run --bin books-api
```

Configuration via environment variables:

| Variable   | Default      | Description                       |
|------------|--------------|-----------------------------------|
| `PORT`     | `3000`       | TCP port to listen on             |
| `BOOKS_DB` | `books.db`   | Path to the SQLite database file  |

## Test

```sh
cargo test
```

## API

All bodies are JSON. Errors are returned as `{"error": "..."}`; validation
failures also include `"details": [...]`.

A book has the shape:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719" }
```

`title` and `author` are required and must be non-blank. `year` (optional) must be
between 1 and 9999. `isbn` (optional) must be an ISBN-10 or ISBN-13; hyphens are
stripped on storage and ISBNs must be unique.

| Method   | Path          | Description                                  | Success |
|----------|---------------|----------------------------------------------|---------|
| `POST`   | `/books`      | Create a book                                | `201`   |
| `GET`    | `/books`      | List books; `?author=` filters (case-insensitive exact match) | `200` |
| `GET`    | `/books/{id}` | Get one book                                 | `200`   |
| `PUT`    | `/books/{id}` | Replace a book (full body, same validation)  | `200`   |
| `DELETE` | `/books/{id}` | Delete a book                                | `204`   |
| `GET`    | `/health`     | Health check: `{"status": "ok"}`             | `200`   |

Error statuses: `400` validation or malformed JSON, `404` unknown id, `409`
duplicate ISBN, `500` internal error.

### Examples

```sh
curl -i -X POST localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'

curl 'localhost:3000/books?author=Frank%20Herbert'
curl -i -X DELETE localhost:3000/books/1
```

## Layout

- `src/book.rs` — domain types and validation
- `src/db.rs` — SQLite storage
- `src/lib.rs` — router and HTTP handlers
- `src/main.rs` — server entry point
- `tests/api.rs` — HTTP integration tests; unit tests live alongside the modules

## Notes

The store is guarded by a `Mutex` and queries run synchronously on the request
task. That is appropriate for a single-node, low-traffic service with SQLite; for
heavier load, move queries to `spawn_blocking` or use a connection pool.
