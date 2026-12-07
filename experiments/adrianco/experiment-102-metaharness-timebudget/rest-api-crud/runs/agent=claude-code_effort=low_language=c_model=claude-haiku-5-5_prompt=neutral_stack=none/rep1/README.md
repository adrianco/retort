# Book Collection API (C + SQLite)

A small REST service for managing a book collection. It is written in C (C11/GNU),
uses a minimal built-in HTTP/1.1 server and JSON parser, and stores data in SQLite.

## Requirements

- A C compiler (`cc`/`clang`/`gcc`) and `make`
- SQLite 3 development files
  - macOS: provided by the system SDK, nothing to install
  - Debian/Ubuntu: `sudo apt install libsqlite3-dev`
  - Fedora: `sudo dnf install sqlite-devel`
  - Homebrew: `brew install sqlite` (picked up through `pkg-config`)
- `curl` (only for `make smoke`)

## Build, test, run

```sh
make            # builds bin/books-api
make test       # unit + integration tests (bin/run-tests)
make smoke      # starts the server and checks every endpoint over HTTP with curl
make run        # starts the server on 127.0.0.1:8080
make clean
```

Configuration is through environment variables:

| Variable  | Default       | Meaning                          |
|-----------|---------------|----------------------------------|
| `PORT`    | `8080`        | TCP port                         |
| `HOST`    | `127.0.0.1`   | IPv4 address to bind             |
| `DB_PATH` | `books.db`    | SQLite database file (created)   |

```sh
PORT=3000 DB_PATH=/tmp/books.db ./bin/books-api
```

## API

All bodies are JSON. Errors are returned as `{"error": "<message>"}`.

A book has the shape:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}
```

`year` and `isbn` may be `null` when unset.

| Method | Path            | Description                                    | Success |
|--------|-----------------|------------------------------------------------|---------|
| POST   | `/books`        | Create a book                                  | 201 (+ `Location`) |
| GET    | `/books`        | List all books; `?author=` filters             | 200     |
| GET    | `/books/{id}`   | Get one book                                   | 200     |
| PUT    | `/books/{id}`   | Replace a book (full update)                   | 200     |
| DELETE | `/books/{id}`   | Delete a book                                  | 204     |
| GET    | `/health`       | Liveness check, returns `{"status":"ok"}`      | 200     |

Request body for POST and PUT:

| Field    | Type    | Required | Rules                                          |
|----------|---------|----------|------------------------------------------------|
| `title`  | string  | yes      | non-blank, at most 500 characters              |
| `author` | string  | yes      | non-blank, at most 500 characters              |
| `year`   | integer | no       | 0 to 9999                                      |
| `isbn`   | string  | no       | at most 32 characters                          |

Notes:

- `?author=` matches the whole author name, case-insensitively (`author=frank herbert`
  matches `Frank Herbert`). An empty `author=` is rejected with 400.
- PUT replaces every field, so omitted optional fields are cleared.
- Unknown JSON fields are ignored.

### Status codes

| Code | When |
|------|------|
| 400  | Malformed JSON, validation failure, non-numeric or zero id |
| 404  | Unknown route or book id |
| 405  | Method not supported on the route (response includes `Allow`) |
| 411  | POST/PUT without `Content-Length` |
| 413  | Body larger than 1 MiB |
| 431  | Request headers larger than 8 KiB |
| 501  | `Transfer-Encoding` (chunked) is not supported |
| 500  | Internal/database error |

## Example

```sh
make run &
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl 'localhost:8080/books?author=Frank%20Herbert'
curl -X DELETE localhost:8080/books/1
```

## Layout

```
src/
  main.c      socket server and startup configuration
  http.c/.h   request parsing, response writing, query decoding
  api.c/.h    routing and handlers (pure: takes a request, fills a response)
  book.c/.h   validation and SQLite persistence
  json.c/.h   small JSON parser and string writer
  strbuf.c/.h growable string buffer
tests/        unit tests (json/http) and API tests against an in-memory database
scripts/      end-to-end smoke test over real sockets
```

## Limitations

- The server handles one connection at a time, with a 5-second socket timeout, so it
  suits development and small workloads rather than production traffic.
- Each connection carries a single request (`Connection: close`); there is no keep-alive
  and no chunked request bodies.
- ISBNs are not checked for format or uniqueness.
