# Book Collection API

A REST API for managing a book collection, written in Erlang/OTP. It uses only
OTP applications (no external dependencies). Books are stored in an embedded
`dets` table on disk, which is OTP's built-in embedded database.

## Requirements

- Erlang/OTP 27 or newer (uses the built-in `json` module; developed on OTP 29)
- rebar3

## Build, test, run

```sh
rebar3 compile
rebar3 eunit          # runs the unit and integration tests
rebar3 shell          # starts the application
```

With the shell running, the API listens on `http://127.0.0.1:8080`.

To start the application from a release-style command line instead:

```sh
rebar3 compile
erl -pa _build/default/lib/*/ebin -eval 'application:ensure_all_started(books_api).'
```

### Configuration

Set these in `src/books_api.app.src` under `env`, or override them with
`-books_api port N -books_api db_file '"path.dets"'` on the `erl` command line:

| Key       | Default       | Meaning                          |
|-----------|---------------|----------------------------------|
| `port`    | `8080`        | HTTP port (bound to 127.0.0.1)   |
| `db_file` | `books.dets`  | Path of the dets database file   |

## API

All request and response bodies are JSON. Errors return `{"error": "..."}`.
Validation failures return `422` with a `details` list naming each bad field.

| Method | Path            | Description                                   | Success |
|--------|-----------------|-----------------------------------------------|---------|
| POST   | `/books`        | Create a book                                 | `201`   |
| GET    | `/books`        | List books; `?author=` filters (case-insensitive exact match) | `200` |
| GET    | `/books/{id}`   | Get one book                                  | `200`   |
| PUT    | `/books/{id}`   | Replace a book (full update)                  | `200`   |
| DELETE | `/books/{id}`   | Delete a book                                 | `204`   |
| GET    | `/health`       | Health check                                  | `200`   |

A book has the shape:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441172719"}
```

- `title` and `author` are required non-empty strings.
- `year` is optional, an integer from 0 to 9999 (`null` if omitted).
- `isbn` is optional, a string (`null` if omitted).

### Examples

```sh
curl -i -X POST http://127.0.0.1:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

curl -s 'http://127.0.0.1:8080/books?author=frank%20herbert'
curl -s http://127.0.0.1:8080/books/1
curl -i -X PUT http://127.0.0.1:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -i -X DELETE http://127.0.0.1:8080/books/1
curl -s http://127.0.0.1:8080/health
```

### Status codes

| Code | When                                              |
|------|---------------------------------------------------|
| 200  | Successful read or update                         |
| 201  | Book created                                      |
| 204  | Book deleted                                      |
| 400  | Body is not valid JSON                            |
| 404  | Unknown route, malformed or unknown book id       |
| 405  | Method not allowed on `/books` or `/books/{id}`   |
| 413  | Request body larger than 1 MiB                    |
| 422  | Body is valid JSON but fails validation           |
| 500  | Unexpected server error                           |

## Layout

```
src/
  books_app.erl       application callback
  books_sup.erl       top-level supervisor
  books_store.erl     dets-backed storage (gen_server, owns id counter)
  books_validate.erl  input validation
  books_api.erl       routing and request handling
  books_http.erl      HTTP/1.1 transport over gen_tcp
test/
  books_api_tests.erl eunit tests (handler-level and HTTP-level)
```

## Notes

- The HTTP server is intentionally minimal. It handles one request per
  connection (`Connection: close`) and does not support chunked request bodies.
  Put a reverse proxy in front of it if you need TLS or keep-alive.
- The `dets` file is created on first start. Delete it to reset the collection.
