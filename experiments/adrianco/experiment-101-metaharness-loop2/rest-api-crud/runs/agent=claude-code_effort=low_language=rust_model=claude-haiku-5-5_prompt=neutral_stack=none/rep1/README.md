# books-api

A REST API for managing a book collection, built with Rust, Axum, and SQLite
(bundled via `rusqlite`, so no system SQLite install is needed).

## Requirements

- Rust toolchain (stable, with `cargo`) — install from https://rustup.rs

## Setup and run

```bash
cargo build
cargo run                      # listens on http://127.0.0.1:3000
```

Configuration via environment variables:

| Variable        | Default     | Purpose                         |
|-----------------|-------------|---------------------------------|
| `PORT`          | `3000`      | TCP port to listen on           |
| `BOOKS_DB_PATH` | `books.db`  | Path to the SQLite database file |

Example:

```bash
PORT=8080 BOOKS_DB_PATH=/tmp/books.db cargo run
```

## Running tests

```bash
cargo test
```

Unit tests cover input validation (`src/model.rs`); integration tests in
`tests/api.rs` exercise every endpoint against an in-memory database.

## API

All request and response bodies are JSON.

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| GET    | `/health`     | Health check (verifies DB connectivity)      | 200     |
| POST   | `/books`      | Create a book                                | 201     |
| GET    | `/books`      | List books; optional `?author=` filter       | 200     |
| GET    | `/books/{id}` | Get one book                                 | 200     |
| PUT    | `/books/{id}` | Replace a book's fields                      | 200     |
| DELETE | `/books/{id}` | Delete a book                                | 204     |

### Book fields

| Field    | Type    | Required | Notes                                   |
|----------|---------|----------|-----------------------------------------|
| `id`     | integer | (output) | Assigned by the server                  |
| `title`  | string  | yes      | Non-blank after trimming                |
| `author` | string  | yes      | Non-blank after trimming                |
| `year`   | integer | no       | Between 0 and 9999                      |
| `isbn`   | string  | no       | Blank values are stored as `null`       |

`?author=` matches case-insensitively and exactly (not a substring match).

### Examples

```bash
# Create
curl -i -X POST http://127.0.0.1:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

# List / filter
curl http://127.0.0.1:3000/books
curl 'http://127.0.0.1:3000/books?author=Frank%20Herbert'

# Get, update, delete
curl http://127.0.0.1:3000/books/1
curl -X PUT http://127.0.0.1:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert"}'
curl -i -X DELETE http://127.0.0.1:3000/books/1
```

### Errors

Errors return a JSON body `{"error": "..."}`:

- `400` — malformed JSON, or validation failure. Validation failures include
  `"details"`, listing every problem, e.g.
  `{"error":"validation failed","details":["title is required","author is required"]}`
- `404` — no book with that id
- `500` — unexpected server error (details are logged, not returned)
