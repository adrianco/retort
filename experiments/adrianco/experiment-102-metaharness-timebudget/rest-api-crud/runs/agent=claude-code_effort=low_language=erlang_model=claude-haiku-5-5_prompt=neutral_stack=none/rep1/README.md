# Book Collection API

A REST API for managing a book collection, written in Erlang/OTP with
[Cowboy](https://github.com/ninenines/cowboy) for HTTP and
[esqlite](https://github.com/mmzeeman/esqlite) for SQLite storage. JSON is
handled by the `json` module built into OTP 27+.

## Requirements

- Erlang/OTP 27 or newer (tested with OTP 29)
- [rebar3](https://rebar3.org)
- A C compiler (esqlite bundles and compiles SQLite)

## Setup and run

```sh
rebar3 compile
rebar3 shell          # starts the app on port 8080 with ./books.db
```

Inside the shell the API is available at `http://localhost:8080`.

Configuration is via application environment (`src/book_api.app.src` defaults):

| Key        | Default     | Meaning                                  |
|------------|-------------|------------------------------------------|
| `port`     | `8080`      | HTTP port                                |
| `database` | `books.db`  | SQLite file path (`":memory:"` also works) |

To change them, create a `sys.config` file and pass it to the shell:

```erlang
%% sys.config
[{book_api, [{port, 9000}, {database, "/var/data/books.db"}]}].
```

```sh
rebar3 shell --config sys.config
```

### macOS note

`rebar.config` contains an `overrides` entry for esqlite's darwin link flags.
Without it the SQLite NIF fails to link on recent macOS toolchains
(`Undefined symbols: _main`). The override is harmless on other platforms.

## API

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| POST   | `/books`      | Create a book                                | 201 + `Location` |
| GET    | `/books`      | List books; optional `?author=` (case-insensitive exact match) | 200 |
| GET    | `/books/{id}` | Get one book                                 | 200 |
| PUT    | `/books/{id}` | Replace a book (same fields as POST)         | 200 |
| DELETE | `/books/{id}` | Delete a book                                | 204 |
| GET    | `/health`     | Health check, verifies the database responds | 200 (503 if DB fails) |

Book representation:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}
```

Fields:

- `title`, `author`: required, non-empty strings (trimmed), max 255 characters.
- `year`: optional integer between 0 and 9999 (`null` or omitted for none).
- `isbn`: optional ISBN-10 or ISBN-13; hyphens and spaces are stripped before storage.

Errors are JSON:

- `400` for malformed JSON or unreadable bodies.
- `422` for validation failures, e.g. `{"errors": ["title is required"]}`.
- `404` for an unknown or non-numeric id.
- `405` for unsupported methods.

### Examples

```sh
curl -i -X POST localhost:8080/books -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-441-17271-9"}'

curl 'localhost:8080/books?author=Frank%20Herbert'
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'content-type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE localhost:8080/books/1
curl localhost:8080/health
```

## Tests

```sh
rebar3 eunit
```

- `test/book_validation_tests.erl`: unit tests for input validation.
- `test/book_api_integration_tests.erl`: starts the full application on an
  ephemeral port with an in-memory database and exercises every endpoint over
  HTTP (CRUD, filtering, validation, 404/405, health).

## Project layout

```
rebar.config                      build, dependencies, esqlite override
src/book_api.app.src              application resource file
src/book_api_app.erl              application start: routes + listener
src/book_api_sup.erl              supervisor for the store
src/book_store.erl                gen_server owning the SQLite connection
src/book_validation.erl           payload validation
src/book_http.erl                 JSON reply/decode helpers
src/book_books_handler.erl        /books
src/book_item_handler.erl         /books/{id}
src/book_health_handler.erl       /health
test/                             EUnit tests
```
