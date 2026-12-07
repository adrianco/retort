# Book API

A small REST service for managing a book collection. Written in Rust with
[axum](https://crates.io/crates/axum) and SQLite (via `rusqlite`, bundled — no
system SQLite install required).

## Requirements

- Rust toolchain (stable, edition 2024 — Rust 1.85+) with `cargo`
- A C compiler (needed once to build the bundled SQLite)

## Build, test, run

```sh
cargo build
cargo test                     # unit + integration tests
cargo run                      # starts on http://127.0.0.1:3000
```

Configuration (environment variables, both optional):

| Variable    | Default           | Purpose                       |
|-------------|-------------------|-------------------------------|
| `BIND_ADDR` | `127.0.0.1:3000`  | Address the server listens on |
| `BOOKS_DB`  | `books.db`        | Path to the SQLite database   |

## Data model

| Field    | Type    | Required | Notes                                          |
|----------|---------|----------|------------------------------------------------|
| `id`     | integer | —        | Assigned by the server                         |
| `title`  | string  | yes      | Trimmed; must not be blank                     |
| `author` | string  | yes      | Trimmed; must not be blank                     |
| `year`   | integer | no       | 1–9999                                         |
| `isbn`   | string  | no       | ISBN-10 or ISBN-13, checksum-verified; hyphens are stripped and it is stored normalized; unique |

## Endpoints

| Method   | Path          | Success                    | Description                                   |
|----------|---------------|----------------------------|-----------------------------------------------|
| `GET`    | `/health`     | `200`                      | Liveness check: `{"status":"ok"}`             |
| `POST`   | `/books`      | `201` + `Location` header  | Create a book                                 |
| `GET`    | `/books`      | `200`                      | List books; optional `?author=` (case-insensitive exact match) |
| `GET`    | `/books/{id}` | `200`                      | Get one book                                  |
| `PUT`    | `/books/{id}` | `200`                      | Replace a book's fields (same validation as POST) |
| `DELETE` | `/books/{id}` | `204`                      | Delete a book                                 |

### Examples

```sh
curl -i -X POST localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-306-40615-7"}'

curl 'localhost:3000/books?author=frank%20herbert'
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -i -X DELETE localhost:3000/books/1
```

### Errors

All error responses are JSON of the form `{"error": "..."}`.

| Status | When                                                              |
|--------|-------------------------------------------------------------------|
| `400`  | Invalid JSON, non-numeric id, or validation failure (validation also includes a `details` array listing every problem) |
| `404`  | No book with that id                                              |
| `409`  | ISBN already used by another book                                 |
| `500`  | Unexpected database or server failure                             |

## Project layout

```
src/
  main.rs    entry point: reads config, opens DB, serves
  lib.rs     router and HTTP handlers
  book.rs    domain types, input validation, ISBN normalization
  db.rs      SQLite storage layer
  error.rs   error type and JSON error responses
tests/
  api.rs     end-to-end tests against the router with an in-memory DB
```
