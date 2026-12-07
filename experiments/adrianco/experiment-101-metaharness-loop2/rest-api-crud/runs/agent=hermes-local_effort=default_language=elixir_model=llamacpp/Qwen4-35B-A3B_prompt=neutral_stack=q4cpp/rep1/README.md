# Books API

A REST service for managing a book collection, built with Elixir.

## Stack

| Concern      | Choice                                                        |
| ------------ | ------------------------------------------------------------- |
| Language     | Elixir (`~> 1.15`; developed on Elixir 1.20 / OTP 29)          |
| HTTP server  | Bandit                                                         |
| Routing      | Plug.Router                                                    |
| Database     | SQLite via `exqlite` (NIF driver with a bundled amalgamation)  |
| JSON         | Jason                                                          |
| Tests        | ExUnit — unit, router (Plug.Test) and end-to-end HTTP          |

## Setup

Prerequisites: Elixir/OTP and a C toolchain (`cc`, `make`). `exqlite`
compiles the bundled SQLite amalgamation at build time, so no system SQLite
installation is required.

```bash
mix deps.get
mix compile
```

## Run

```bash
mix run --no-halt
```

* Listens on `http://localhost:4000` by default. Override with `PORT`:

  ```bash
  PORT=8080 mix run --no-halt
  ```

* Data is stored in `./books.db`, created and migrated automatically on
  first boot. Point it elsewhere with `BOOKS_API_DB`:

  ```bash
  BOOKS_API_DB=/path/to/books.db mix run --no-halt
  ```

## Test

```bash
mix test
```

The suite covers:

* `test/books_test.exs` — unit tests for the context layer (validation
  rules, CRUD behaviour, author filtering)
* `test/router_test.exs` — every endpoint through the real Plug pipeline
  (status codes, JSON shapes, validation and error cases)
* `test/http_test.exs` — the full lifecycle over real sockets against a
  live Bandit server

## API

All request and response bodies are JSON. Errors use the shape
`{"error": "<message>"}`.

| Method & path     | Description                        | Success            | Errors        |
| ----------------- | ---------------------------------- | ------------------ | ------------- |
| `GET /health`     | Liveness probe                     | `200` `{"status":"ok"}` | —        |
| `POST /books`     | Create a book                      | `201` + book       | `400`         |
| `GET /books`      | List books (optional `?author=`)   | `200` + array      | —             |
| `GET /books/:id`  | Fetch one book                     | `200` + book       | `404`         |
| `PUT /books/:id`  | Update a book (partial updates ok) | `200` + book       | `400` / `404` |
| `DELETE /books/:id` | Delete a book                    | `204` (no body)    | `404`         |

A book looks like:

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0261103283"
}
```

### Validation rules

* `title` — **required**, non-empty string (surrounding whitespace trimmed)
* `author` — **required**, non-empty string
* `year` — optional; integers accepted as-is, numeric strings like `"1937"`
  are coerced, anything else is a `400`
* `isbn` — optional; strings are trimmed, `null`/empty clears the field
* Unknown fields are ignored
* `PUT` is a partial update: omitted fields keep their current values, an
  explicit `null` clears an optional field, and `title`/`author` must remain
  valid after the merge
* Non-numeric or unknown `:id` values return `404`
* `?author=` is a case-insensitive substring (partial) match; LIKE
  wildcards in the filter are treated literally. A missing or blank filter
  means "no filter"

### Examples

```bash
# health check
curl -i http://localhost:4000/health

# create
curl -s -X POST http://localhost:4000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'

# list / filter by author
curl -s http://localhost:4000/books
curl -s 'http://localhost:4000/books?author=tolkien'

# fetch / update / delete
curl -s http://localhost:4000/books/1
curl -s -X PUT http://localhost:4000/books/1 \
  -H 'Content-Type: application/json' -d '{"year":1966}'
curl -i -X DELETE http://localhost:4000/books/1
```

## Design notes

* `BooksAPI.Repo` wraps a single SQLite connection in a GenServer, so all
  database access is serialized through one process — simple and safe at
  this scale. The schema (`books`: id, title, author, year, isbn) is applied
  automatically on boot.
* `BooksAPI.Books` is the context layer: validation plus CRUD, returning
  tagged tuples (`{:error, :invalid, message}`, `{:error, :not_found}`,
  `{:error, {:storage, reason}}`, …) instead of raising.
* `BooksAPI.Router` is a plain `Plug.Router`. Request bodies are read and
  JSON-decoded explicitly (with a 10 MB cap), so malformed input always
  produces a clean `400` rather than a crash.
* `BooksAPI.Application` supervises the repo and — outside of the test
  environment — the Bandit listener.