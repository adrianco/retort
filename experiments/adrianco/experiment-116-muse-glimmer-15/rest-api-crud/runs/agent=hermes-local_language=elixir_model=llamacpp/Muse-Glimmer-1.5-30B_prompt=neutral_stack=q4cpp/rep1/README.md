# Books API

REST API for managing a book collection, built with Elixir, Plug, Bandit,
and SQLite (via Exqlite).

## Endpoints

- `GET /health` — health check, returns `{"status":"ok"}`
- `POST /books` — create a book (`title` and `author` required; `year` and
  `isbn` optional). Returns `201` with the created book, or `400` on
  validation / invalid JSON.
- `GET /books` — list all books. Optional `?author=` filter (case-insensitive
  substring match).
- `GET /books/{id}` — get one book, or `404`.
- `PUT /books/{id}` — update a book (`title` and `author` required; omitted
  `year`/`isbn` are preserved, explicit `null` clears them). Returns `200`,
  `400`, or `404`.
- `DELETE /books/{id}` — delete a book. Returns `204` (empty body) or `404`.

Errors are JSON: `{"error": "<message>"}`.

## Setup and run

Requires Elixir 1.20+ / Erlang OTP 29 (and a C compiler, for the Exqlite NIF).

    mix deps.get
    mix run --no-halt

The server listens on port 4000 by default. Override with:

    PORT=8080 BOOKS_API_DB=/tmp/books.db mix run --no-halt

Data is stored in a SQLite file (`books.db` in the working directory unless
`BOOKS_API_DB` is set).

## Tests

    mix test

## Examples

    curl -s localhost:4000/health
    curl -s -X POST localhost:4000/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl -s 'localhost:4000/books?author=herbert'
    curl -s localhost:4000/books/1
    curl -s -X PUT localhost:4000/books/1 -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
    curl -s -X DELETE localhost:4000/books/1
