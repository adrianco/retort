# Book Collection REST API

A REST API service for managing a book collection, built in **Rust** with
[axum](https://github.com/tokio-rs/axum) and
[rusqlite](https://github.com/rusqlite/rusqlite) (SQLite, bundled — no
system SQLite required).

## Requirements

- Rust toolchain (stable, edition 2021; tested with rustc 1.100)
- A C compiler for the bundled SQLite build (clang/gcc — present by default
  on macOS/Linux dev machines)

## Setup & run

```sh
cargo run
```

The server starts on `http://0.0.0.0:8080` and stores books in `books.db`
(SQLite file) in the current directory. Configuration via environment
variables:

| Variable   | Default       | Meaning                     |
|------------|---------------|-----------------------------|
| `BIND_ADDR`| `0.0.0.0:8080`| Address to listen on        |
| `BOOKS_DB` | `books.db`    | SQLite database file path   |

Example:

```sh
BIND_ADDR=127.0.0.1:3000 BOOKS_DB=/tmp/my-books.db cargo run
```

Release build:

```sh
cargo build --release
./target/release/book-api
```

## Endpoints

All responses are JSON. Errors have the shape `{"error": "<message>"}`.

| Method | Path         | Description                                   | Success |
|--------|--------------|-----------------------------------------------|---------|
| GET    | `/health`    | Health check                                   | 200 `{"status":"ok"}` |
| POST   | `/books`     | Create a book                                  | 201 + book |
| GET    | `/books`     | List books; optional `?author=` filter         | 200 + array |
| GET    | `/books/{id}`| Get one book                                   | 200 + book |
| PUT    | `/books/{id}`| Replace a book                                 | 200 + book |
| DELETE | `/books/{id}`| Delete a book                                  | 204 |

### Book fields

- `id` (integer, generated)
- `title` (string, **required**)
- `author` (string, **required**)
- `year` (integer, optional)
- `isbn` (string, optional)

### Validation & status codes

- `title` and `author` are required; blank/whitespace-only values are
  rejected with **400**.
- Malformed JSON or a non-numeric `{id}` → **400**.
- Unknown book id on GET/PUT/DELETE → **404**.
- `PUT` replaces the whole record: omitted optional fields (`year`, `isbn`)
  are cleared.
- `GET /books?author=<text>` filters by author using a case-insensitive
  substring match (LIKE wildcards in the filter are treated literally).
  No match returns `200` with `[]`.

## Examples

```sh
# Health check
curl -i http://localhost:8080/health

# Create
curl -i -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List all / filter by author
curl 'http://localhost:8080/books'
curl 'http://localhost:8080/books?author=herbert'

# Get / update / delete
curl http://localhost:8080/books/1
curl -i -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune (Anniversary Edition)","author":"Frank Herbert","year":1990}'
curl -i -X DELETE http://localhost:8080/books/1

# Validation error
curl -i -X POST http://localhost:8080/books -H 'Content-Type: application/json' -d '{"author":"Nobody"}'
```

## Tests

```sh
cargo test
```

The suite includes unit tests (input validation, storage layer) and HTTP
integration tests that drive the real axum router in-process against an
in-memory SQLite database (`tests/api.rs`): creation, listing + author
filtering, get/update/delete, 404s, validation failures (400), malformed
JSON, and the health check.

## Project layout

```
src/main.rs      binary entrypoint (binds TCP, serves the router)
src/lib.rs       library root; re-exports app() and AppState
src/handlers.rs  HTTP handlers + routing
src/models.rs    Book / BookInput types + validation rules
src/store.rs     SQLite storage (schema + queries)
src/error.rs     AppError -> JSON error responses
tests/api.rs     end-to-end HTTP integration tests
```
