# Book API

A REST API for managing a book collection, built with Elixir, Plug, Bandit and
SQLite (via `exqlite`).

## Requirements

- Elixir 1.15+ and Erlang/OTP (tested with Elixir 1.20 / OTP 29)

## Setup

```sh
mix deps.get
```

## Run

```sh
mix run --no-halt
```

The server listens on port `4000` by default. Configure with environment variables:

| Variable       | Default     | Purpose                    |
| -------------- | ----------- | -------------------------- |
| `PORT`         | `4000`      | HTTP port                  |
| `BOOK_DB_PATH` | `books.db`  | SQLite database file path  |

The database file and its table are created automatically on first start.

## Test

```sh
mix test
```

Tests cover the storage layer (`test/book_api/store_test.exs`) and the HTTP
endpoints end to end (`test/book_api/router_test.exs`). Router tests use an
in-memory database.

## Endpoints

All request and response bodies are JSON.

| Method | Path          | Description                                  | Success       |
| ------ | ------------- | -------------------------------------------- | ------------- |
| POST   | `/books`      | Create a book                                | 201 + body    |
| GET    | `/books`      | List books; optional `?author=` exact filter | 200           |
| GET    | `/books/{id}` | Get one book                                 | 200           |
| PUT    | `/books/{id}` | Partially update a book (sent fields only)   | 200 + body    |
| DELETE | `/books/{id}` | Delete a book                                | 204           |
| GET    | `/health`     | Health check (verifies database access)      | 200           |

Book fields: `title` (string, required), `author` (string, required),
`year` (integer 0–9999, optional), `isbn` (string, optional).

### Examples

```sh
curl -i -X POST localhost:4000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

curl localhost:4000/books?author=Frank%20Herbert
curl -X PUT localhost:4000/books/1 -H 'content-type: application/json' -d '{"year":1966}'
curl -i -X DELETE localhost:4000/books/1
curl localhost:4000/health
```

### Errors

| Status | Meaning                                                  |
| ------ | -------------------------------------------------------- |
| 400    | Body is not a valid JSON object                          |
| 404    | Unknown route, or no book with that id                   |
| 422    | Validation failed, e.g. `{"errors":{"title":"is required"}}` |
| 503    | Database unavailable (health check)                      |

Notes: `isbn` is not required to be unique. Author filtering is an exact,
case-sensitive match.
