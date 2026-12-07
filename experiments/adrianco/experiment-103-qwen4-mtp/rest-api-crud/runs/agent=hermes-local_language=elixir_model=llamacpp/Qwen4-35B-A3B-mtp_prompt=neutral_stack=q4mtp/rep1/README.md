# Books API

A REST API service for managing a book collection, built with Elixir.

- **HTTP:** [Plug](https://hexdocs.pm/plug) + [Bandit](https://hexdocs.pm/bandit)
- **Database:** SQLite via [exqlite](https://hexdocs.pm/exqlite) (bundled amalgamation; compiles a small C NIF, so a C compiler and `make` are needed — no system SQLite required)
- **JSON:** [Jason](https://hexdocs.pm/jason)

## Requirements

- Elixir ~> 1.15 / OTP 26+ (developed and verified on Elixir 1.20 / OTP 29)
- A C toolchain (`cc`, `make`) for the exqlite NIF build

## Setup

```bash
mix deps.get
mix compile
```

## Run

```bash
mix run --no-halt
```

The server listens on `http://localhost:8080` by default. Configuration via
environment variables:

| Variable        | Default                          | Meaning              |
|-----------------|----------------------------------|----------------------|
| `PORT`          | `8080`                           | HTTP port            |
| `BOOKS_API_DB`  | `<tmpdir>/books_api_<env>.db`    | SQLite database path |

Example:

```bash
PORT=9090 BOOKS_API_DB=./books.db mix run --no-halt
```

## Test

```bash
mix test
```

The suite covers three layers:

- `test/books_test.exs` — unit tests for validation and CRUD against a real
  temporary SQLite database
- `test/router_test.exs` — full Plug pipeline tests (routing, JSON bodies,
  status codes) via `Plug.Test`
- `test/api_test.exs` — end-to-end tests driving a live Bandit server over
  raw HTTP sockets

## API

All requests and responses are JSON. Error responses use the shape
`{"error": "<message>"}`.

| Method | Path         | Description                                   | Success |
|--------|--------------|-----------------------------------------------|---------|
| GET    | `/health`    | Health check                                  | 200     |
| GET    | `/books`     | List all books (optional `?author=` filter)   | 200     |
| POST   | `/books`     | Create a book                                 | 201     |
| GET    | `/books/:id` | Fetch one book                                | 200     |
| PUT    | `/books/:id` | Update a book (partial updates supported)     | 200     |
| DELETE | `/books/:id` | Delete a book                                 | 204     |

Book fields: `id` (generated), `title` (required), `author` (required),
`year` (optional integer), `isbn` (optional string).

- `POST`/`PUT` return **400** when `title` or `author` is missing/blank, or
  when `year` is not an integer.
- Unknown book ids return **404**; unknown routes return a JSON 404.
- `PUT` is lenient: fields omitted from the body keep their current values;
  pass `null` to clear an optional field. The merged book is re-validated.
- `?author=` is a case-insensitive **substring** match; SQL LIKE wildcards
  (`%`, `_`) inside the filter value are treated as literals.

### Examples

```bash
# Health check
curl -i http://localhost:8080/health

# Create
curl -i -X POST http://localhost:8080/books \
  -H 'content-type: application/json' \
  -d '{"title":"Elixir in Action","author":"Saša Jurić","year":2019,"isbn":"9781617294832"}'

# List (optionally filtered by author)
curl -i 'http://localhost:8080/books'
curl -i 'http://localhost:8080/books?author=juri%C4%87'

# Fetch / update / delete
curl -i http://localhost:8080/books/1
curl -i -X PUT http://localhost:8080/books/1 \
  -H 'content-type: application/json' -d '{"year":2020}'
curl -i -X DELETE http://localhost:8080/books/1
```

## Design notes

- `BooksAPI.Application` supervises `BooksAPI.Repo` (a GenServer owning the
  single SQLite connection — all SQL is serialized through it, so there is no
  lock contention and `last_insert_rowid()` is always safe) and Bandit.
- `BooksAPI.Books` holds validation and CRUD, returning tagged tuples
  (`{:ok, value}` / `{:error, reason}`); the router maps reasons to status
  codes and messages.
- The request body is parsed manually with Jason rather than via
  `Plug.Parsers`, so invalid-JSON and non-object-body cases get deterministic
  400 responses, and JSON bodies work even when clients forget the
  `content-type` header.
- In the test environment the application supervisor starts no children;
  each test case supervises its own Repo and Bandit on isolated temporary
  resources (unique DB files, ephemeral ports).