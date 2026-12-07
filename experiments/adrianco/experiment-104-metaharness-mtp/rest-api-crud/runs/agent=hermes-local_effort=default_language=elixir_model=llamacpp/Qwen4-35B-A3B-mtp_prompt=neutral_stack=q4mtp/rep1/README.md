# Books API

A REST API service for managing a book collection, written in **Elixir**.

- **HTTP**: [Plug](https://hexdocs.pm/plug) router served by [Bandit](https://hexdocs.pm/bandit)
- **Storage**: SQLite via [exqlite](https://hexdocs.pm/exqlite) (bundled amalgamation — no system SQLite needed)
- **JSON**: [Jason](https://hexdocs.pm/jason)

## Requirements

- Elixir / Erlang/OTP (tested on Elixir 1.20, OTP 29)
- A C toolchain (`cc` + `make`) — exqlite compiles a bundled SQLite amalgamation as a NIF on first build (~30s)

## Setup

```bash
mix deps.get
mix compile
```

## Run

```bash
mix run --no-halt
```

The server listens on port **4000** by default. Override with environment
variables:

```bash
PORT=8080 BOOKS_API_DB=/tmp/books.db mix run --no-halt
```

| Variable        | Default                          | Meaning                    |
|-----------------|----------------------------------|----------------------------|
| `PORT`          | `4000`                           | HTTP listen port           |
| `BOOKS_API_DB`  | `./books.db`                     | SQLite database file path  |

## Test

```bash
mix test
```

Tests use a throwaway database in the system temp dir and never bind a port
unless a test explicitly starts Bandit on an ephemeral port. The suite covers
unit tests (domain validation/CRUD), router tests (Plug.Test), and raw-socket
end-to-end HTTP tests.

## API

All responses are JSON. Errors are `{"error": "<message>"}`.

| Method | Path           | Description                              | Success |
|--------|----------------|------------------------------------------|---------|
| GET    | `/health`      | Health check                             | 200     |
| POST   | `/books`       | Create a book                            | 201     |
| GET    | `/books`       | List all books (`?author=` filter)       | 200     |
| GET    | `/books/:id`   | Fetch one book                           | 200     |
| PUT    | `/books/:id`   | Update a book                            | 200     |
| DELETE | `/books/:id`   | Delete a book                            | 204     |

Unknown routes and ids return 404; validation failures return 400.

### Book fields

| Field  | Type    | Required | Notes                                  |
|--------|---------|----------|----------------------------------------|
| title  | string  | yes      | non-empty                              |
| author | string  | yes      | non-empty                              |
| year   | integer | no       | whole floats accepted, stored as int   |
| isbn   | string  | no       | integers coerced to strings            |

`PUT` semantics: omitted fields keep their stored values; explicit `null`
clears optional fields (`year`, `isbn`). Blanking `title`/`author` is a 400.

`?author=` filtering is a **case-insensitive substring** match with LIKE
metacharacters (`%`, `_`, `\`) escaped, so user input matches literally.

### Examples

```bash
# Health check
curl -i localhost:4000/health

# Create
curl -i -X POST localhost:4000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List + filter
curl -i 'localhost:4000/books?author=herbert'

# Get / update / delete
curl -i localhost:4000/books/1
curl -i -X PUT localhost:4000/books/1 -H 'content-type: application/json' -d '{"year":1970}'
curl -i -X DELETE localhost:4000/books/1
```

## Project layout

```
lib/books_api/application.ex  — OTP app: supervises Repo + Bandit
lib/books_api/repo.ex         — GenServer owning one SQLite connection (all SQL serialized)
lib/books_api/books.ex        — domain layer: validation + CRUD with tagged-tuple errors
lib/books_api/router.ex       — Plug.Router: HTTP <-> domain mapping
test/books_test.exs           — unit tests (validation, CRUD, merge semantics)
test/router_test.exs          — router tests via Plug.Test
test/http_test.exs            — end-to-end tests over real sockets
```