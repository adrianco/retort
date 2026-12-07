# Books API

A REST API service for managing a book collection, written in **Erlang** with
**Cowboy** (HTTP) and **Mnesia** (embedded database — the Erlang equivalent of
SQLite for this stack).

## Features

- `POST /books` — create a book (title, author, year, isbn)
- `GET /books` — list all books, with optional `?author=` filter
- `GET /books/{id}` — fetch a single book
- `PUT /books/{id}` — update a book (partial: only provided fields change)
- `DELETE /books/{id}` — delete a book
- `GET /health` — health check
- JSON responses with appropriate HTTP status codes
- Input validation (`title` and `author` are required)
- Data persisted on disk (Mnesia `disc_copies`); survives restarts

## Requirements

- Erlang/OTP 27 or newer (tested on OTP 29; the service uses the built-in
  `json` module introduced in OTP 27, so there is no JSON dependency)
- rebar3 (tested on 3.28)

Dependencies (fetched automatically by rebar3): `cowboy` 2.21, `ranch`,
`cowlib`. Mnesia, inets (httpc, tests only) and the rest ship with OTP.

## Setup & Run

```sh
rebar3 compile
```

Run the server (interactive shell):

```sh
rebar3 shell
```

`rebar3 shell` does **not** auto-start the application, so start it manually:

```erlang
1> application:ensure_all_started(books).
{ok,[crypto,cowlib,asn1,public_key,ssl,ranch,cowboy,books]}
```

The server now listens on `http://127.0.0.1:8080` and stores data in `./data`.

Alternatively, run it headless (from the project root):

```sh
erl -noshell \
  -pa _build/default/lib/cowlib/ebin \
  -pa _build/default/lib/ranch/ebin \
  -pa _build/default/lib/cowboy/ebin \
  -pa _build/default/lib/books/ebin \
  -eval 'application:ensure_all_started(books), timer:sleep(infinity).'
```

### Configuration

Application environment (set **after** `application:load(books)` and **before**
starting — `set_env` values for a not-yet-loaded app are overwritten by the
`.app` file when it gets loaded):

| Key           | Default  | Description                          |
|---------------|----------|--------------------------------------|
| `port`        | `8080`   | TCP port (`0` = OS-assigned)         |
| `storage_dir` | `"data"` | Mnesia data directory                |

Example:

```erlang
application:load(books),
application:set_env(books, port, 9090),
application:set_env(books, storage_dir, "/tmp/books"),
application:ensure_all_started(books).
```

## API

All request and response bodies are JSON. Errors are returned as
`{"error": "<message>"}`.

### `GET /health`

`200` → `{"status":"ok"}`

### `POST /books`

Creates a book. `title` and `author` are required (non-empty strings);
`year` (integer or numeric string) and `isbn` (string) are optional.
Whitespace is trimmed; an unknown field is ignored.

```sh
curl -X POST http://127.0.0.1:8080/books \
  -H 'content-type: application/json' \
  -d '{"title":"The Hobbit","author":"J. R. R. Tolkien","year":1937,"isbn":"978-0261103283"}'
```

`201 Created` with a `Location: /books/{id}` header and the created book:

```json
{"author":"J. R. R. Tolkien","id":1,"isbn":"978-0261103283","title":"The Hobbit","year":1937}
```

`400` on missing/blank/non-string `title` or `author`, invalid JSON, a
non-object body, or an invalid `year`/`isbn`. `413` if the body exceeds 1 MiB.

### `GET /books`

`200` → JSON array of all books, ordered by id (`[]` when empty).

Optional filter: `?author=<text>` — case-insensitive **substring** match on
the author, e.g. `GET /books?author=tolkien`. A valueless `?author` (or a
non-string filter) lists all books.

### `GET /books/{id}`

`200` → the book. `404` if it does not exist (a non-numeric id also yields
`404`).

### `PUT /books/{id}`

Updates a book. The update is a **merge**: include only the fields you want
to change; omitted fields keep their current values. `"year": null` /
`"isbn": null` clear those optional fields. Same validation rules as
`POST` for the fields provided.

```sh
curl -X PUT http://127.0.0.1:8080/books/1 \
  -H 'content-type: application/json' \
  -d '{"year":1938}'
```

`200` → the updated book. `404` if the book does not exist. `400` on an
invalid payload.

### `DELETE /books/{id}`

`204 No Content` on success (empty body). `404` if the book does not exist.

### Other

- Unknown routes → `404`.
- Unsupported methods on a known route → `405` with an `Allow` header.

## Tests

```sh
rebar3 eunit
```

- `test/books_json_tests.erl` — unit tests for the pure JSON
  encode/decode/validation layer (26 tests).
- `test/books_http_tests.erl` — end-to-end integration tests: the real
  application is started on an ephemeral port against a throwaway Mnesia
  directory and every endpoint is exercised over real HTTP via `httpc`
  (20 tests covering health, CRUD, validation, filtering, 404/405/413-style
  error paths).

## Design notes

- **Storage**: Mnesia with `disc_copies` — data persists in `storage_dir`
  across restarts. Bootstrap order matters: set the directory, create the
  schema, start Mnesia, create the table, then `wait_for_tables` (disc tables
  load asynchronously; reading them too early would reset the ID counter).
- **IDs**: dense positive integers from an ETS counter owned by the listener
  worker, re-synced from `max(existing ids)` on every start. IDs of deleted
  books can be reused; a failed re-sync aborts startup rather than risking
  ID collisions.
- **JSON**: the OTP built-in `json` module (OTP ≥ 27) — no external JSON
  dependency. Request bodies must be JSON objects; responses are objects or
  arrays.
- **Supervision**: `books_sup` (one_for_all) supervises a single
  `books_listener` gen_server that owns the Cowboy listener and the ID
  counter; if the listener process dies, the worker restarts it. On shutdown
  the listener is stopped (and waited for) before Mnesia is stopped.