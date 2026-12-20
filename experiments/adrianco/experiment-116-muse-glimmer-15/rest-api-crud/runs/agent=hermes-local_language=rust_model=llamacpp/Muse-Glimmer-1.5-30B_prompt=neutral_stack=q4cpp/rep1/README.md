# Book API

A REST API for managing a book collection, written in Rust with Axum and
SQLite (via `rusqlite`, bundled — no system SQLite needed).

## Setup

Requires a Rust toolchain (1.70+):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

## Run

    cargo run

The server listens on `http://0.0.0.0:3000` by default and creates a
`books.db` SQLite file in the working directory. Override with:

    PORT=8080 DATABASE_PATH=/tmp/books.db cargo run

## Test

    cargo test

## Endpoints

| Method | Path            | Description                          | Success |
|--------|-----------------|--------------------------------------|---------|
| GET    | `/health`       | Health check: `{"status":"ok"}`      | 200     |
| POST   | `/books`        | Create a book                        | 201     |
| GET    | `/books`        | List books; `?author=` filters (case-insensitive substring) | 200 |
| GET    | `/books/{id}`   | Get one book                         | 200 / 404 |
| PUT    | `/books/{id}`   | Replace a book                       | 200 / 404 |
| DELETE | `/books/{id}`   | Delete a book                        | 204 / 404 |

Book JSON: `{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}`.
`title` and `author` are required and must be non-empty (400 otherwise);
`year` and `isbn` are optional. Errors return `{"error": "..."}`.

## Examples

    curl -X POST localhost:3000/books -H 'content-type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:3000/books?author=Herbert'
    curl localhost:3000/books/1
    curl -X PUT localhost:3000/books/1 -H 'content-type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
    curl -X DELETE localhost:3000/books/1
    curl localhost:3000/health
