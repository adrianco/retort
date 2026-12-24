# Book Collection REST API (Rust)

A small REST service for managing a book collection, built with
[axum](https://github.com/tokio-rs/axum) on Tokio and stored in SQLite via
[rusqlite](https://github.com/rusqlite/rusqlite). SQLite is compiled in (`bundled` feature),
so you don't need a system SQLite library.

## Requirements

- Rust 1.80+ (stable) and Cargo

## Build & run

```bash
cargo run --release
```

The server listens on `127.0.0.1:3000` and stores data in `./books.db` by default.
Environment variables:

| Variable        | Default          | Description                     |
|-----------------|------------------|---------------------------------|
| `BIND_ADDR`     | `127.0.0.1:3000` | Address/port to listen on       |
| `DATABASE_PATH` | `books.db`       | SQLite database file path       |

## Run tests

```bash
cargo test
```

The unit tests (in `src/lib.rs`) cover validation and the database layer. The integration
tests (in `tests/api.rs`) run every endpoint against an in-memory SQLite database.

## API

A book has this shape:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593" }
```

| Method | Path          | Description                                     | Success |
|--------|---------------|-------------------------------------------------|---------|
| GET    | `/health`     | Health check (also checks the database)         | 200     |
| POST   | `/books`      | Create a book                                   | 201     |
| GET    | `/books`      | List books; optional `?author=` filter          | 200     |
| GET    | `/books/{id}` | Get one book                                    | 200     |
| PUT    | `/books/{id}` | Replace a book's fields                         | 200     |
| DELETE | `/books/{id}` | Delete a book                                   | 204     |

### Validation

- `title` and `author` are required and can't be empty or whitespace-only.
- `year` is optional; if given it must be an integer between -9999 and 9999.
- `isbn` is optional; if given it must be a 10-digit ISBN (the last character may be `X`)
  or a 13-digit ISBN. Hyphens and spaces are allowed.
- The `author` filter is an exact match that ignores case.

### Errors

Errors come back as JSON:

- `400 Bad Request`: the JSON is malformed or the id isn't an integer, e.g. `{"error": "..."}`
- `404 Not Found`: no book has that id, or the route doesn't exist
- `422 Unprocessable Entity`: validation failed, e.g.
  `{"error": "validation failed", "details": ["title is required"]}`

### Examples

```bash
curl -X POST localhost:3000/books -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
curl 'localhost:3000/books?author=Frank%20Herbert'
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1966}'
curl -X DELETE localhost:3000/books/1
curl localhost:3000/health
```
