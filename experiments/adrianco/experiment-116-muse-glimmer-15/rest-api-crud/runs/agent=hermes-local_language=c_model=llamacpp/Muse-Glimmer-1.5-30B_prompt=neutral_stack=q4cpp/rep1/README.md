# Book API

A REST API for managing a book collection, written in **C** using raw
BSD sockets, [SQLite](https://www.sqlite.org/) for storage, and
[cJSON](https://github.com/DaveGamble/cJSON) for JSON handling.

## Endpoints

| Method | Path          | Description                              |
|--------|---------------|------------------------------------------|
| GET    | `/health`     | Health check — `{"status":"ok"}`         |
| POST   | `/books`      | Create a book (201)                       |
| GET    | `/books`      | List all books; `?author=` filters (case-insensitive exact match) |
| GET    | `/books/{id}` | Get one book (404 if missing)            |
| PUT    | `/books/{id}` | Replace a book (404 if missing)          |
| DELETE | `/books/{id}` | Delete a book (204, 404 if missing)      |

Books look like:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}
```

`title` and `author` are required, non-empty strings. `year` (integer)
and `isbn` (string) are optional. Invalid bodies return `400` with an
`{"error": ...}` JSON body.

## Setup

Requires a C compiler, `make`, and the SQLite3 and cJSON libraries
(`sqlite3` and `cjson` Homebrew formulae on macOS; on Debian/Ubuntu:
`sudo apt install libsqlite3-dev libcjson-dev`). The `Makefile`
auto-detects Homebrew kegs and falls back to `pkg-config`.

```sh
make            # builds ./book-api
```

## Run

```sh
make run        # or: ./book-api
# PORT=8080 DB_PATH=books.db ./book-api
```

Defaults: port `8080`, database file `books.db` (created automatically).

Example:

```sh
curl -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:8080/books?author=Frank%20Herbert'
curl localhost:8080/health
```

## Tests

```sh
make test       # builds and runs tests/test_api.py (8 integration tests)
```

The tests start the server on port 18099 against a temporary database
and exercise health, create, list/filter, get, update, validation,
delete, and error handling over real HTTP.
