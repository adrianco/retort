# Book API

REST API for managing a book collection, built with Elixir, Plug,
Bandit, and SQLite (via Exqlite). Data is stored in a SQLite file
(`books.db` by default); `title` and `author` are required.

## Requirements

- Elixir ~> 1.20 and Erlang/OTP 29 (a C compiler and `make` are needed
  to build the Exqlite NIF)

## Setup

    mix deps.get
    mix compile

## Run

    mix run --no-halt

The server listens on port 4000 by default. Override with:

    PORT=8080 BOOKS_API_DB=/tmp/books.db mix run --no-halt

## API

All responses are JSON. Errors are returned as `{"error": "<message>"}`.

- `GET /health` — health check. `200 {"status":"ok"}`
- `POST /books` — create a book. Body: `{"title": "...", "author": "...",
  "year": 1965, "isbn": "..."}` (`year` and `isbn` optional).
  Returns `201` with the created book, or `400` if `title`/`author`
  are missing/blank or a field has the wrong type.
- `GET /books` — list all books. Optional `?author=` filter:
  case-insensitive substring match on the author.
- `GET /books/{id}` — get one book, or `404`.
- `PUT /books/{id}` — update a book. Omitted fields keep their stored
  values; an explicit `null` for `year`/`isbn` clears them.
  Returns `200`, `400` on validation failure, or `404`.
- `DELETE /books/{id}` — delete a book. Returns `204` (empty body),
  or `404`.

## Tests

    mix test

16 tests cover the domain layer (validation, CRUD, author filtering),
the router via `Plug.Test` (status codes, JSON, 400/404 handling), and
an end-to-end lifecycle over real HTTP against a Bandit server.
