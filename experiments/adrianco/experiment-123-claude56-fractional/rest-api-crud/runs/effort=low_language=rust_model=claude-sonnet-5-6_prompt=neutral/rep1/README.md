# Books API

A REST API for managing a book collection, built with Rust, [axum](https://github.com/tokio-rs/axum) and SQLite.

## Setup and run

Requires a recent stable Rust toolchain and a C compiler (SQLite is compiled from source and bundled).

```sh
cargo run --release
```

| Variable        | Default          | Meaning              |
|-----------------|------------------|----------------------|
| `BIND_ADDR`     | `127.0.0.1:3000` | Listen address       |
| `DATABASE_PATH` | `books.db`       | SQLite database file |

## Test

```sh
cargo test
```

## Endpoints

| Method | Path          | Success | Description |
|--------|---------------|---------|-------------|
| GET    | `/health`     | 200     | Health check, including the database |
| POST   | `/books`      | 201     | Create a book; `Location` header points to it |
| GET    | `/books`      | 200     | List books; `?author=` filters by exact name, ignoring ASCII case |
| GET    | `/books/{id}` | 200     | Get one book |
| PUT    | `/books/{id}` | 200     | Replace a book; omitted `year` / `isbn` are cleared |
| DELETE | `/books/{id}` | 204     | Delete a book (empty body) |

Body for POST and PUT:

```json
{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}
```

`title` and `author` are required and must not be blank. `year` (integer) and `isbn` (string) are optional; `isbn` format and uniqueness are not checked. Surrounding whitespace is trimmed.

Errors are JSON, for example `{"error": "title is required"}`:

- 400: missing or blank required field, malformed JSON, or non-integer ID
- 404: unknown book or route
- 405: unsupported method
- 415: missing `Content-Type: application/json`
- 422: wrong JSON type for a field
- 500: internal error

## Example

```sh
curl -i -X POST http://127.0.0.1:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl 'http://127.0.0.1:3000/books?author=Frank%20Herbert'
```
