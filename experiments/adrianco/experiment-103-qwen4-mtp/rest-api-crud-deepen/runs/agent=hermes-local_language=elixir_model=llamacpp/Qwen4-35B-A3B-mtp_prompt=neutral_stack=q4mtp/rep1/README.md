# Books API

A REST API service for managing a book collection, built in **Elixir**.

- **HTTP:** Plug.Router on Bandit
- **Storage:** SQLite via `exqlite` (embedded — no database server to run)
- **JSON:** Jason

## Features

- `GET /health` — health check
- `POST /books` — create a book (`title`, `author` required; `year`, `isbn` optional)
- `GET /books` — list all books, with an optional `?author=` filter
  (case-insensitive substring match)
- `GET /books/:id` — fetch a single book
- `PUT /books/:id` — update a book
- `DELETE /books/:id` — delete a book
- JSON responses with appropriate status codes (201/200/204/400/404/500)
- Input validation: `title` and `author` are required and must be non-blank
  strings; `year` must be an integer (numeric strings are coerced)

## Setup

Requires Elixir/OTP (developed on Elixir 1.20 / OTP 29). `exqlite` compiles a
bundled SQLite amalgamation, so a C toolchain (Xcode command line tools or
similar) is needed for the first compile.

```bash
mix deps.get
mix compile
```

## Run

```bash
mix run --no-halt
# or, for an interactive shell with the server running:
iex -S mix
```

The server listens on `http://localhost:4000` by default. Environment
variables:

| Variable       | Default    | Meaning                          |
| -------------- | ---------- | -------------------------------- |
| `PORT`         | `4000`     | HTTP port                        |
| `BOOKS_API_DB` | `books.db` | SQLite database file (created)   |

Example:

```bash
PORT=8080 BOOKS_API_DB=/tmp/books.db mix run --no-halt
```

## Test

```bash
mix test
```

The suite covers three layers:

1. **Unit tests** (`test/books_test.exs`) — the `BooksAPI.Books` module:
   validation, CRUD, author filtering (including LIKE-wildcard escaping),
   each against an isolated temporary SQLite database.
2. **Router integration tests** (`test/router_test.exs`) — every endpoint via
   `Plug.Test`, asserting status codes, JSON bodies, and content types.
3. **End-to-end HTTP tests** (`test/http_test.exs`) — a full lifecycle
   (create → list → filter → fetch → update → delete → 404) against a real
   Bandit server over raw TCP sockets.

## API

All request and response bodies are JSON. Errors are returned as
`{"error": "<message>"}`.

### `GET /health`

```bash
curl http://localhost:4000/health
# => 200 {"status": "ok"}
```

### `POST /books`

```bash
curl -X POST http://localhost:4000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441172719"}'
# => 201 {"id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441172719"}
```

`title` and `author` are required (non-blank strings); a request missing
either returns `400`. `year` and `isbn` are optional.

### `GET /books` and `GET /books?author=<name>`

```bash
curl http://localhost:4000/books
# => 200 [{"id": 1, "title": "Dune", ...}, ...]

curl 'http://localhost:4000/books?author=herbert'
# => 200 [books whose author contains "herbert", case-insensitive]
```

### `GET /books/:id`

```bash
curl http://localhost:4000/books/1
# => 200 {...}   or   404 {"error": "book not found"}
```

### `PUT /books/:id`

```bash
curl -X PUT http://localhost:4000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1990}'
# => 200 {...updated book...}
```

`title` and `author` must be present; omitted `year`/`isbn` keys keep their
current values, an explicit `null` clears them.

### `DELETE /books/:id`

```bash
curl -i -X DELETE http://localhost:4000/books/1
# => 204 (empty body)   or   404 {"error": "book not found"}
```

## Project layout

```
lib/books_api/application.ex  # OTP application: supervises Repo + Bandit
lib/books_api/repo.ex         # GenServer wrapping one SQLite connection
lib/books_api/books.ex        # validation + CRUD (tagged-tuple errors)
lib/books_api/router.ex       # Plug.Router HTTP interface
test/                         # unit, router, and end-to-end HTTP tests
```