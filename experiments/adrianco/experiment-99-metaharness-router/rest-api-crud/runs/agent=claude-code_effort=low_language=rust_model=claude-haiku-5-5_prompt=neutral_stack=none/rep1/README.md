# Book Collection API

A small REST service for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite (bundled via `rusqlite`, so no
system SQLite install is needed).

## Requirements

- Rust toolchain (stable, with `cargo`) — install via <https://rustup.rs>

## Setup

```sh
cargo build
```

## Run

```sh
cargo run
```

Environment variables (all optional):

| Variable        | Default      | Purpose                         |
|-----------------|--------------|---------------------------------|
| `DATABASE_PATH` | `books.db`   | SQLite database file            |
| `HOST`          | `127.0.0.1`  | Interface to bind               |
| `PORT`          | `3000`       | Port to listen on               |

Example:

```sh
PORT=8080 DATABASE_PATH=./data/books.db cargo run
```

## Test

```sh
cargo test
```

Tests run against an in-memory SQLite database.

## API

Book fields: `title` (required, non-blank), `author` (required, non-blank),
`year` (optional integer, 1–9999), `isbn` (optional ISBN-10 or ISBN-13; hyphens and
spaces are allowed and stripped, and the check digit is validated).

| Method | Path          | Description                                        | Success        |
|--------|---------------|----------------------------------------------------|----------------|
| POST   | `/books`      | Create a book                                      | `201` + book   |
| GET    | `/books`      | List books; optional `?author=` (case-insensitive) | `200` + array  |
| GET    | `/books/{id}` | Get one book                                       | `200` + book   |
| PUT    | `/books/{id}` | Replace a book's fields (full update)              | `200` + book   |
| DELETE | `/books/{id}` | Delete a book                                      | `204`          |
| GET    | `/health`     | Health check (verifies database connectivity)      | `200` `{"status":"ok"}` |

A book object looks like:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780306406157"}
```

### Examples

```sh
# Create
curl -i -X POST http://127.0.0.1:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-306-40615-7"}'

# List / filter
curl http://127.0.0.1:3000/books
curl 'http://127.0.0.1:3000/books?author=Frank%20Herbert'

# Get / update / delete
curl http://127.0.0.1:3000/books/1
curl -X PUT http://127.0.0.1:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert"}'
curl -i -X DELETE http://127.0.0.1:3000/books/1

# Health
curl http://127.0.0.1:3000/health
```

### Errors

All error responses are JSON of the form `{"error": "..."}`.

| Status | Cause                                                              |
|--------|--------------------------------------------------------------------|
| 400    | Malformed JSON body, or non-integer id                             |
| 404    | No book with that id                                               |
| 422    | Validation failed; includes `"details": [...]` listing each problem |
| 500    | Unexpected database error (details are logged, not returned)       |
