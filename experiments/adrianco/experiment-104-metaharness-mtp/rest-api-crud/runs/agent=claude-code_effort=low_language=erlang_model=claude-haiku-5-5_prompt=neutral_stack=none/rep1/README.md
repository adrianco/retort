# Book API

A REST API for managing a book collection, written in Erlang/OTP with
[Cowboy](https://ninenines.eu/) for HTTP and [esqlite](https://github.com/mmzeeman/esqlite)
for SQLite storage. JSON is handled by the OTP 27+ built-in `json` module.

## Requirements

- Erlang/OTP 27 or later (tested on OTP 29)
- [rebar3](https://rebar3.org/)
- A C compiler (esqlite builds a SQLite NIF)

## Setup

```sh
rebar3 compile
```

## Run

```sh
rebar3 shell
```

By default the server listens on port `8080` and stores data in `books.db` in the
working directory. Both can be changed with application environment flags:

```sh
erl -pa _build/default/lib/*/ebin \
    -book_api port 8090 \
    -book_api db_path '"/var/lib/book_api/books.db"' \
    -eval 'application:ensure_all_started(book_api).'
```

## API

A book has the shape:

| field    | type            | required | notes                         |
|----------|-----------------|----------|-------------------------------|
| `id`     | integer         | server   | assigned on create            |
| `title`  | string          | yes      | non-empty after trimming      |
| `author` | string          | yes      | non-empty after trimming      |
| `year`   | integer or null | no       | 0 to 9999                     |
| `isbn`   | string or null  | no       |                               |

| Method   | Path             | Description                                          | Success |
|----------|------------------|------------------------------------------------------|---------|
| `POST`   | `/books`         | Create a book. Returns `Location` header.            | 201     |
| `GET`    | `/books`         | List books. Optional `?author=` (case-insensitive).  | 200     |
| `GET`    | `/books/{id}`    | Get one book.                                        | 200     |
| `PUT`    | `/books/{id}`    | Replace a book (full update, same validation).       | 200     |
| `DELETE` | `/books/{id}`    | Delete a book.                                       | 204     |
| `GET`    | `/health`        | Health check, returns `{"status":"ok"}`.             | 200     |

Errors return JSON of the form `{"errors": ["..."]}` with one of:
`400` (validation or malformed JSON), `404` (unknown or non-numeric id),
`405` (method not allowed on the path).

Example:

```sh
curl -i -X POST localhost:8080/books \
     -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl 'localhost:8080/books?author=frank%20herbert'
curl -X DELETE localhost:8080/books/1
```

## Tests

```sh
rebar3 eunit
```

The suite contains 16 tests:

- `book_validate_tests` — input validation rules
- `book_store_tests` — CRUD and author filtering against a real SQLite file
- `book_api_tests` — end-to-end HTTP tests against a live Cowboy listener on an
  ephemeral port

## Layout

```
rebar.config              build config and dependency overrides
src/
  book_api.app.src        application resource
  book_api_app.erl        startup, route table
  book_api_sup.erl        supervisor (owns the store)
  book_store.erl          gen_server owning the SQLite connection
  book_validate.erl       request validation
  book_json.erl           JSON read/reply helpers
  book_*_handler.erl      Cowboy handlers (health, collection, item)
test/                     EUnit suites and shared fixture
```

## Notes

- esqlite 0.8.7's macOS link flags omit `-shared`, so `rebar.config` overrides
  `DRV_LDFLAGS` for esqlite on Darwin. Without this the NIF `.so` is not produced.
- All database access goes through one `gen_server`, which serialises writes.
- `isbn` is not required to be unique.
