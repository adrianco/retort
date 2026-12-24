# Books API

A REST service for managing a book collection, written in Rust with
[axum](https://github.com/tokio-rs/axum) and SQLite (via `rusqlite`).

## Setup

You need a recent stable Rust toolchain and a C compiler (SQLite is compiled
from bundled source, so no system SQLite is required).

```sh
cargo run --release   # start the server on http://127.0.0.1:3000
cargo test            # run the tests
```

| Variable        | Default          | Purpose              |
|-----------------|------------------|----------------------|
| `BIND_ADDR`     | `127.0.0.1:3000` | Address to listen on |
| `DATABASE_PATH` | `books.db`       | SQLite database file |

## Endpoints

| Method | Path          | Success | Notes                                    |
|--------|---------------|---------|------------------------------------------|
| GET    | `/health`     | 200     | Also checks the database                 |
| POST   | `/books`      | 201     | Returns the book and a `Location` header |
| GET    | `/books`      | 200     | Optional `?author=` filter               |
| GET    | `/books/{id}` | 200     |                                          |
| PUT    | `/books/{id}` | 200     | Replaces the whole book                  |
| DELETE | `/books/{id}` | 204     | Empty body                               |

Book fields:

- `title`, `author`: strings, required, must not be blank
- `year`: integer, optional
- `isbn`: string, optional; stored as given, with no format or uniqueness check

`PUT` is a full replacement: optional fields left out become `null`.
`?author=` matches the full author name, ignoring ASCII case.

Errors are returned as `{"error": "message"}`: 400 for invalid input, 404 for
an unknown book or path, 405 for an unsupported method, 415 when the
`Content-Type: application/json` header is missing.

## Example

```sh
curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
# {"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}

curl 'localhost:3000/books?author=Frank%20Herbert'
```
