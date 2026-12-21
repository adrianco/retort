# Book API

REST API for managing a book collection, built with Rust, Axum, and SQLite
(via `rusqlite` with bundled SQLite — no system SQLite install required).

## Setup

Requires a Rust toolchain (1.70+):

    rustup update stable   # or install from https://rustup.rs

No other system dependencies are needed.

## Run

    cargo run

The server listens on `http://localhost:3000` and stores data in `books.db`
(created automatically on first run). Override with environment variables:

    PORT=8080 BOOKS_DB=/path/to/books.db cargo run

## Build / Test

    cargo build
    cargo test

## API

All responses are JSON except `DELETE` on success (`204 No Content`).
Errors are JSON: `{"error": "<message>"}`.

| Method | Path | Description | Success |
|---|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` | 200 |
| POST | `/books` | Create a book (`title`, `author` required; `year`, `isbn` optional) | 201 |
| GET | `/books` | List all books; optional `?author=` filter (case-insensitive exact match) | 200 |
| GET | `/books/{id}` | Get one book | 200 / 404 |
| PUT | `/books/{id}` | Replace a book (full update; `title`, `author` required) | 200 / 404 |
| DELETE | `/books/{id}` | Delete a book | 204 / 404 |

Validation: `title` and `author` must be present and non-blank; `year`, if
given, must be between 0 and 2100. Invalid input returns `400`.

## Examples

    curl -X POST localhost:3000/books -H 'content-type: application/json' \
      -d '{"title":"Pride and Prejudice","author":"Jane Austen","year":1813,"isbn":"978-0141439538"}'

    curl localhost:3000/books
    curl 'localhost:3000/books?author=Jane%20Austen'
    curl localhost:3000/books/1

    curl -X PUT localhost:3000/books/1 -H 'content-type: application/json' \
      -d '{"title":"Emma","author":"Jane Austen","year":1816}'

    curl -X DELETE localhost:3000/books/1
    curl localhost:3000/health
