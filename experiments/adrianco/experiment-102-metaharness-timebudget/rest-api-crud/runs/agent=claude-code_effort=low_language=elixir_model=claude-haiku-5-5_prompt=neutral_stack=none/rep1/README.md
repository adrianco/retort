# Book API

A small REST API for managing a book collection, built with Elixir, Plug/Cowboy and
Ecto backed by an embedded SQLite database.

## Requirements

- Elixir 1.15+ and Erlang/OTP 26+ (developed with Elixir 1.20 / OTP 29)
- A C compiler (exqlite compiles its SQLite NIF on first `deps.get`/`compile`)

## Setup

```bash
mix setup      # fetch deps, create the SQLite database, run migrations
```

## Run

```bash
mix run --no-halt            # listens on port 4000
PORT=8080 mix run --no-halt  # or choose another port
```

The database lives at `priv/book_api_dev.db` (dev) or `priv/book_api_test.db` (test).

## Test

```bash
mix test
```

`mix test` creates and migrates the test database automatically. The suite includes
unit tests for the context/validation layer (`test/book_api/books_test.exs`) and
HTTP-level tests of every endpoint (`test/book_api/router_test.exs`).

## API

All responses are `application/json`.

| Method | Path          | Description                                   | Success |
|--------|---------------|-----------------------------------------------|---------|
| GET    | `/health`     | Health check                                  | 200     |
| POST   | `/books`      | Create a book                                 | 201     |
| GET    | `/books`      | List books; optional `?author=` filter        | 200     |
| GET    | `/books/{id}` | Get one book                                  | 200     |
| PUT    | `/books/{id}` | Update a book (omitted fields are unchanged)  | 200     |
| DELETE | `/books/{id}` | Delete a book                                 | 204     |

A book looks like:

```json
{"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}
```

### Fields

- `title` (string, required, non-blank, max 500 chars)
- `author` (string, required, non-blank, max 255 chars)
- `year` (integer, optional, 0 to next calendar year)
- `isbn` (string, optional, ISBN-10 or ISBN-13; hyphens and spaces are stripped and
  the value is stored normalized). ISBNs must be unique.

The `?author=` filter is an exact match that ignores case (`?author=frank herbert`
matches "Frank Herbert").

### Errors

Errors are JSON objects:

- `400` — body is not a JSON object: `{"error": "request body must be a JSON object"}`
- `404` — unknown book or route: `{"error": "book not found"}` / `{"error": "not found"}`
- `409` — duplicate ISBN: `{"errors": {"isbn": ["has already been taken"]}}`
- `422` — validation failure, e.g. `{"errors": {"title": ["can't be blank"]}}`

## Examples

```bash
curl -i localhost:4000/health

curl -i -X POST localhost:4000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

curl -s "localhost:4000/books?author=Frank%20Herbert"
curl -s -X PUT localhost:4000/books/1 -H 'content-type: application/json' -d '{"year":1966}'
curl -i -X DELETE localhost:4000/books/1
```

## Project layout

```
lib/book_api/application.ex   OTP application; starts Repo and the HTTP server
lib/book_api/router.ex        Plug router (endpoints, JSON handling, error mapping)
lib/book_api/books.ex         Context: create/list/get/update/delete
lib/book_api/books/book.ex    Ecto schema and validations
lib/book_api/repo.ex          Ecto repo (SQLite3 adapter)
priv/repo/migrations/         Database schema
config/                       Configuration (database path, port)
test/                         ExUnit tests
```
