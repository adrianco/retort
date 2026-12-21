# Book API

REST API for managing a book collection, built with Erlang/OTP and Cowboy.

Data is stored in Mnesia, Erlang's embedded persistent database (the
language-equivalent of SQLite), in a `data/` directory by default.

## Prerequisites

- Erlang/OTP 27+ (verified on OTP 29)
- rebar3

## Run

    rebar3 compile
    rebar3 shell

Then in the shell:

    1> application:ensure_all_started(books).

The API listens on port 8080 (change with
`application:set_env(books, port, 9090)` before starting, or via the
app env). Data lives in the `data/` directory (override with
`application:set_env(books, dir, "/some/path")` before starting).

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check: `{"status":"ok"}` |
| POST | `/books` | Create a book. `title` and `author` required; `year` (integer) and `isbn` (string) optional. Returns `201` with the created book. |
| GET | `/books` | List all books. Optional `?author=` filter (case-insensitive substring match). |
| GET | `/books/{id}` | Get one book, or `404`. |
| PUT | `/books/{id}` | Replace a book (`title` and `author` required). `200`, or `404` if missing. |
| DELETE | `/books/{id}` | Delete a book. `204`, or `404` if missing. |

Invalid JSON and missing/invalid fields return `400` with a JSON error
body; unknown paths return `404`; unsupported methods return `405`.

Example:

    curl -X POST localhost:8080/books -H 'content-type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:8080/books?author=Herbert'

## Tests

    rebar3 eunit

Integration tests start the real server on an ephemeral port with a
temporary Mnesia directory and exercise every endpoint via `httpc`.
