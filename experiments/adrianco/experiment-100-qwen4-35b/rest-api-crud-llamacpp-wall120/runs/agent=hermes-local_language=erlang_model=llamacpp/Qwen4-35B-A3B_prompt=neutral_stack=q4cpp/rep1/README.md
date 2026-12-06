# Books API

A REST API service for managing a book collection, written in **Erlang/OTP**.

- **HTTP server:** [Cowboy](https://github.com/ninenines/cowboy) 2.21 (REST state machine)
- **JSON:** [jsx](https://github.com/talentdeficit/jsx) 3.1
- **Storage:** [Mnesia](https://www.erlang.org/doc/apps/mnesia) — Erlang's built-in
  embedded database (the language-equivalent of SQLite for this task), persisted
  with `disc_copies` under `books_data/` by default.

## Requirements

- Erlang/OTP 26 or newer (developed and tested on OTP 29)
- rebar3 (dependencies are fetched from hex.pm automatically)

## Setup

```sh
rebar3 compile
```

That's it — rebar3 resolves and builds `cowboy` and `jsx` into `_build/`.

## Run

Start the application (listens on port **8080** by default):

```sh
rebar3 compile
erl -noshell -pa _build/default/lib/*/ebin \
    -eval 'application:ensure_all_started(books), timer:sleep(infinity).'
```

Or interactively, in which case start the application yourself:

```sh
rebar3 shell
1> application:ensure_all_started(books).
```

### Configuration

Both settings are Erlang application environment variables for the `books`
app, set *before* starting it:

| Setting      | Default          | Meaning                                    |
|--------------|------------------|--------------------------------------------|
| `port`       | `8080`           | TCP port for the HTTP listener (`0` = ephemeral) |
| `mnesia_dir` | `books_data/` (absolutised) | Directory for the Mnesia schema and data files |

Example:

```erlang
application:set_env(books, port, 9090),
application:set_env(books, mnesia_dir, "/tmp/books_dev"),
application:ensure_all_started(books).
```

## Endpoints

| Method | Path           | Description                                    | Success | Errors |
|--------|----------------|------------------------------------------------|---------|--------|
| GET    | `/health`      | Health check                                   | 200 `{"status":"ok"}` | — |
| GET    | `/books`       | List all books; optional `?author=` substring filter (case-insensitive) | 200 `[book, ...]` | — |
| POST   | `/books`       | Create a book                                  | 201 book + `Location` header | 400 validation/JSON error |
| GET    | `/books/{id}`  | Fetch one book                                 | 200 book | 400 bad id, 404 not found |
| PUT    | `/books/{id}`  | Replace a book (full update)                   | 200 book | 400 validation error, 404 not found |
| DELETE | `/books/{id}`  | Delete a book                                  | 204 | 404 not found |

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`year` and `isbn` are optional and rendered as `null` when absent.
`title` and `author` are **required** (non-empty strings after trimming);
`year` must be an integer (a numeric string such as `"1965"` is also
accepted); `isbn` must be a string.

### Examples

```sh
# health check
curl http://127.0.0.1:8080/health

# create
curl -X POST http://127.0.0.1:8080/books \
     -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list, and list filtered by author (case-insensitive substring match)
curl http://127.0.0.1:8080/books
curl 'http://127.0.0.1:8080/books?author=herbert'

# fetch / update / delete
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 \
     -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE http://127.0.0.1:8080/books/1
```

Validation errors come back as `400` with a human-readable message:

```json
{"error": "title is required"}
```

## Tests

```sh
rebar3 eunit   # unit tests: validation rules + storage layer (31 tests)
rebar3 ct      # end-to-end HTTP integration tests (19 tests)
```

- `test/books_validate_tests.erl` — unit tests for input validation and
  normalisation (`books_validate`).
- `test/books_store_tests.erl` — unit/integration tests for the Mnesia-backed
  storage layer (`books_store`): CRUD, author filtering, id sequencing.
- `test/books_SUITE.erl` — Common Test suite that boots the real application
  (Cowboy on an ephemeral port, Mnesia in a temp directory) and exercises
  every endpoint over HTTP with `httpc`, asserting status codes, JSON bodies
  and the `Location` header.

## Project layout

```
src/books.app.src       application resource file
src/books_app.erl       application behaviour (starts the supervisor)
src/books_sup.erl       supervisor (single Cowboy listener child)
src/books_handler.erl   Cowboy REST handler: routing, status codes, JSON
src/books_validate.erl  pure input validation / normalisation
src/books_store.erl     Mnesia storage: CRUD + author filter + id counter
test/                   eunit + common_test suites
```

## Notes on the storage design

- Book ids are dense positive integers drawn from an atomic ETS counter that
  is re-synchronised with the highest stored id on every start, so ids are
  never reused after a restart or a delete.
- All writes run inside Mnesia transactions; reads of single books use
  `mnesia:dirty_read` (ids are immutable and reads are advisory).
- The `?author=` filter is a case-insensitive substring match (ASCII case
  folding only, so UTF-8 author names are never mangled).