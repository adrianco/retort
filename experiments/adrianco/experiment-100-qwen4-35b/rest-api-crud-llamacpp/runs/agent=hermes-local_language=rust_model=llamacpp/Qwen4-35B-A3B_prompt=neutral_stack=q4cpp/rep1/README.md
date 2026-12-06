# book-api

A small REST API for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and stored in
[SQLite](https://sqlite.org/) via
[rusqlite](https://github.com/rusqlite/rusqlite) (bundled, no external server
needed).

## Features

- `POST /books` — create a book (title, author, year, isbn)
- `GET /books` — list books, with an optional `?author=` filter
- `GET /books/{id}` — fetch a single book
- `PUT /books/{id}` — update a book
- `DELETE /books/{id}` — delete a book
- `GET /health` — health check
- JSON responses with appropriate HTTP status codes
- Input validation (title and author are required)
- SQLite storage

## Requirements

- Rust (stable) with Cargo
- A C toolchain to compile the bundled SQLite. On macOS the Xcode Command
  Line Tools are enough (`xcode-select --install`).

## Setup & run

```bash
# from the project directory
cargo run
```

The server listens on `http://0.0.0.0:3000` by default and stores data in
`books.db` in the current directory.

Configuration via environment variables:

| Variable        | Default    | Description               |
|-----------------|------------|---------------------------|
| `PORT`          | `3000`     | Port to bind              |
| `DATABASE_PATH` | `books.db` | SQLite database file path |

Example:

```bash
PORT=8080 DATABASE_PATH=/tmp/books.db cargo run
```

## Building

```bash
cargo build --release
./target/release/book-api
```

## Testing

```bash
cargo test
```

The test suite spins up the full router in-process against an isolated
in-memory SQLite database and covers health, CRUD, author filtering,
validation, and 404 handling.

## API examples

Create a book:

```bash
curl -s -X POST http://localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
```

List all books:

```bash
curl -s http://localhost:3000/books
```

List books by an author (case-insensitive substring match):

```bash
curl -s 'http://localhost:3000/books?author=herbert'
```

Fetch one book:

```bash
curl -s http://localhost:3000/books/1
```

Update a book:

```bash
curl -s -X PUT http://localhost:3000/books/1 \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
```

Delete a book:

```bash
curl -s -X DELETE http://localhost:3000/books/1
```

Health check:

```bash
curl -s http://localhost:3000/health
```

## Status codes

| Situation                    | Status |
|------------------------------|--------|
| Book created                 | 201    |
| Successful read / update     | 200    |
| Successful delete            | 204    |
| Validation error (bad input) | 400    |
| Book not found               | 404    |
| Unexpected storage failure   | 500    |

Error responses have the shape `{ "error": "<message>" }`.

## Project layout

```
src/
  main.rs        # binary entrypoint: boots the HTTP server
  lib.rs         # library root: wires state + router, public helpers
  models.rs      # Book / BookInput / NewBook types
  db.rs          # SQLite repository (BookRepo)
  handlers.rs    # axum handlers + router
  validation.rs  # input validation
  error.rs       # ApiError -> HTTP mapping
tests/
  api.rs         # in-process integration tests
```
