# Book API

REST API for managing a book collection, built with Elixir, Plug/Bandit, and SQLite (via Exqlite).

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` |
| POST | `/books` | Create a book (`title` and `author` required; `year`, `isbn` optional) |
| GET | `/books` | List all books; optional `?author=` case-insensitive substring filter |
| GET | `/books/{id}` | Get a single book |
| PUT | `/books/{id}` | Update a book (`title` and `author` required; omitted `year`/`isbn` are kept, explicit `null` clears them) |
| DELETE | `/books/{id}` | Delete a book (204 on success) |

Errors are returned as JSON, e.g. `{"error":"validation failed","errors":{"title":"title is required"}}` with a 400 status, and `{"error":"book not found"}` with 404.

## Setup and run

Prerequisites: Elixir ~> 1.20 / OTP 29 and a C compiler + make (for the Exqlite NIF).

```bash
mix deps.get
mix compile
mix run --no-halt
```

The server listens on port 4000 by default. Configure with environment variables:

```bash
PORT=8080 BOOKS_API_DB=/tmp/books.db mix run --no-halt
```

The SQLite database file is created automatically on first start.

## Tests

```bash
mix test
```

Includes unit tests for validation/CRUD, Plug.Test router tests, and a raw-socket HTTP lifecycle test against a real Bandit server.

## Example

```bash
curl -X POST localhost:4000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl 'localhost:4000/books?author=herbert'
```
