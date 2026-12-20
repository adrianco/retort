# Book API

REST API for managing a book collection, implemented in Erlang/OTP with
Cowboy. Data is stored in Mnesia, OTP's embedded disk-based database
(the language-equivalent of SQLite for Erlang). JSON encoding/decoding
uses the OTP built-in `json` module. No native dependencies.

## Requirements

- Erlang/OTP 27+ (developed and tested on OTP 29)
- `rebar3` 3.x

## Run

```sh
rebar3 shell
# in the shell:
application:ensure_all_started(books).
```

The server listens on port **4000** by default. To change the port or
the Mnesia data directory, set the application environment before
starting:

```erlang
application:load(books),
application:set_env(books, port, 8080),
application:set_env(books, mnesia_dir, "data/mnesia"),
application:ensure_all_started(books).
```

Or build a release with `rebar3 release` and start it with
`_build/default/rel/books/bin/books console`.

## Tests

```sh
rebar3 eunit
```

The suite in `test/books_api_tests.erl` starts the real server on an
ephemeral port with a temporary Mnesia directory and exercises every
endpoint over HTTP (`httpc`), including validation errors, the
`?author=` filter, 404s, and persistence across an application
restart. All 8 tests must pass.

## API

All responses are JSON. Errors are `{"error": "<message>"}`.

| Method | Path | Description |
|---|---|---|
| `GET` | `/health` | Health check — `200 {"status":"ok"}` |
| `POST` | `/books` | Create a book — `201` with the created book (and a `Location` header) |
| `GET` | `/books` | List all books, sorted by id. Optional `?author=` filter: case-insensitive substring match on the author |
| `GET` | `/books/{id}` | Get one book — `404` if it does not exist |
| `PUT` | `/books/{id}` | Replace a book (full update) — `200`, `404` if it does not exist |
| `DELETE` | `/books/{id}` | Delete a book — `204` with an empty body, `404` if it does not exist |

Book fields:

- `title` (string, **required**, non-empty)
- `author` (string, **required**, non-empty)
- `year` (integer, optional)
- `isbn` (string, optional)

Missing/empty `title` or `author`, a non-integer `year`, a non-string
`isbn`, malformed JSON, or a non-object body all return `400`.

## Example

```sh
curl -X POST localhost:4000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

curl localhost:4000/books?author=herbert
curl localhost:4000/books/1
curl -X PUT localhost:4000/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -X DELETE localhost:4000/books/1
curl localhost:4000/health
```

## Layout

- `src/books_app.erl` / `src/books_sup.erl` — application and supervisor
- `src/books_server.erl` — starts Mnesia and the Cowboy listener
- `src/books_store.erl` — Mnesia storage, validation, ID allocation
- `src/books_handler.erl` — `/books` and `/books/{id}` handlers
- `src/health_handler.erl` — `/health`
- `test/books_api_tests.erl` — HTTP integration tests
