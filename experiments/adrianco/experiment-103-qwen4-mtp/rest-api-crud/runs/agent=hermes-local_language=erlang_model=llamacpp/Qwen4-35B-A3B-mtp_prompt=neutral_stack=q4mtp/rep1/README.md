# Book Collection REST API

A REST service for managing a book collection, written in Erlang/OTP.

- **HTTP server:** [Cowboy](https://ninenines.eu/projects/cowboy/) 2.21
- **Storage:** [Mnesia](https://www.erlang.org/doc/apps/mnesia) — Erlang's
  built-in embedded database (the language-equivalent of SQLite; zero native
  dependencies, data persisted as `disc_copies` on disk)
- **JSON:** OTP's built-in `json` module (no extra dependency)

## Requirements

- Erlang/OTP 27 or newer (the built-in `json` module requires OTP 27+;
  developed and tested on OTP 29)
- rebar3

## Build

    rebar3 compile

## Run

`rebar3 shell` does not auto-start the project application, so start it
from the shell it drops you into:

    rebar3 shell
    1> application:ensure_all_started(books_api).

The server listens on `http://localhost:8080` by default.

Alternatively, run without the shell (from the project directory):

    erl -noshell -pa _build/default/lib/*/ebin \
        -eval 'application:ensure_all_started(books_api), receive shutdown -> ok end.'

## Configuration

Application environment, set **after** `application:load(books_api)` and
**before** starting the app:

| Key           | Default                  | Meaning                              |
|---------------|--------------------------|--------------------------------------|
| `port`        | `8080`                   | HTTP port (`0` picks an ephemeral port) |
| `storage_dir` | `~/.books_api/mnesia`    | Mnesia schema/data directory         |

Example:

    1> application:load(books_api).
    2> application:set_env(books_api, port, 9090).
    3> application:set_env(books_api, storage_dir, "/tmp/books_data").
    4> application:ensure_all_started(books_api).

## API

A book object looks like this (`year` and `isbn` are `null` when unset):

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "9780441013593"
}
```

| Method | Path          | Description                          | Success | Errors            |
|--------|---------------|--------------------------------------|---------|-------------------|
| GET    | `/health`     | Health check                         | 200     | 405               |
| POST   | `/books`      | Create a book                        | 201 + `Location` header | 400 |
| GET    | `/books`      | List all books (`?author=` filter)   | 200     | 405               |
| GET    | `/books/{id}` | Get one book                         | 200     | 404, 405          |
| PUT    | `/books/{id}` | Update a book (full replacement)     | 200     | 400, 404, 405     |
| DELETE | `/books/{id}` | Delete a book                        | 204     | 404, 405          |

- **Validation:** `title` and `author` are required (non-empty after
  trimming whitespace). `year` is optional and must be an integer (numeric
  strings such as `"1965"` are accepted). `isbn` is optional and must be a
  string. Invalid input returns `400` with `{"error": "<message>"}`.
- **Author filter:** `GET /books?author=<text>` matches books whose author
  contains `<text>` as a case-insensitive substring. An empty
  `?author=` (or no parameter) lists all books.
- All responses are `application/json`. Errors have the shape
  `{"error": "<message>"}`. Wrong methods return `405` with an `Allow`
  header; unknown paths return `404`.
- IDs are dense integers assigned by the server, starting at 1.
- `PUT` replaces the whole book record (send all fields you want to keep).

## Example session

    curl -s http://localhost:8080/health
    # {"status":"ok"}

    curl -s -X POST http://localhost:8080/books \
         -H 'content-type: application/json' \
         -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
    # 201 Created, Location: /books/1

    curl -s http://localhost:8080/books
    curl -s "http://localhost:8080/books?author=herbert"
    curl -s http://localhost:8080/books/1

    curl -s -X PUT http://localhost:8080/books/1 \
         -H 'content-type: application/json' \
         -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013594"}'

    curl -s -i -X DELETE http://localhost:8080/books/1   # 204 No Content
    curl -s http://localhost:8080/books/1                # 404 {"error":"book not found"}

## Tests

    rebar3 eunit

- `test/books_store_tests.erl` — unit tests for the store: validation rules
  (required/optional fields, type coercion), CRUD, ID allocation, sorting,
  and case-insensitive author filtering.
- `test/books_api_http_tests.erl` — end-to-end tests: boots the real Cowboy
  server on an ephemeral port and exercises every endpoint and status code
  (200/201/204/400/404/405) over real HTTP via `httpc`.

## Project layout

    src/books_api_app.erl    application behaviour; storage bootstrap + supervisor startup
    src/books_api_sup.erl    supervisor; Cowboy listener (catch-all dispatch)
    src/books_store.erl      Mnesia-backed store: validation, CRUD, ID counter
    src/books_handler.erl    Cowboy handler: routing, JSON responses, status codes
    test/                    eunit suites (see above)

## Notes

- Data persists in the `storage_dir` (Mnesia `disc_copies`); restart the
  app and your books are still there.
- Mnesia is bootstrapped manually (`set_env dir` → `create_schema` →
  `start`) from `books_api_app:start/2`, which is why it is deliberately
  not listed in the application's `applications` list.