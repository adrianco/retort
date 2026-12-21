# Book API (Erlang)

REST API for managing a book collection, built with Erlang/OTP, Cowboy,
and Mnesia (OTP's embedded, disk-based database — the language-equivalent
embedded store). JSON is handled with jsx.

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` |
| POST | `/books` | Create a book. `title` and `author` required; `year` (integer) and `isbn` (string) optional. Returns `201` with the created book. |
| GET | `/books` | List all books. Optional `?author=` filter (case-insensitive substring match). |
| GET | `/books/{id}` | Get one book by ID, or `404`. |
| PUT | `/books/{id}` | Update a book (provided fields overwrite, others are kept). `400` on invalid input, `404` if missing. |
| DELETE | `/books/{id}` | Delete a book — `204` on success, `404` if missing. |

Invalid JSON or a missing/empty `title`/`author` returns `400` with
`{"error": "..."}`.

## Setup

Requires Erlang/OTP 27+ and rebar3.

    rebar3 compile

## Run

    rebar3 shell

then, in the shell:

    application:ensure_all_started(books).

The server listens on port 8080 (data stored in `./MnesiaDir`, created
automatically). To use a different port or directory, set the app env
before starting:

    application:set_env(books, port, 8081).
    application:set_env(books, db_dir, "/tmp/books-db").
    application:ensure_all_started(books).

Alternatively, build a release with `rebar3 release` and start it with
`_build/default/rel/books/bin/books start`.

## Examples

    curl -X POST localhost:8080/books -H 'content-type: application/json' \
         -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
    curl 'localhost:8080/books?author=herbert'
    curl localhost:8080/books/1
    curl -X PUT localhost:8080/books/1 -H 'content-type: application/json' \
         -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
    curl -X DELETE localhost:8080/books/1
    curl localhost:8080/health

## Tests

    rebar3 eunit

5 tests: 4 unit tests for input validation plus one HTTP integration
test that starts the server on an ephemeral port and exercises every
endpoint (health, create/get, validation `400`s, list + `?author=`
filter, update/delete, and `404`s).

## Layout

- `src/books_app.erl` — application start: Mnesia bootstrap + Cowboy listener.
- `src/books_handler.erl` — HTTP handler / routing.
- `src/books_store.erl` — Mnesia persistence and validation.
