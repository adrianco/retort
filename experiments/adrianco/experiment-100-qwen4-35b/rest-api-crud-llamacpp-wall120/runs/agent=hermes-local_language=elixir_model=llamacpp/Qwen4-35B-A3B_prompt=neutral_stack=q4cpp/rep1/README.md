# Book API

A small REST service for managing a book collection, written in Elixir.

* **HTTP:** [Plug](https://hexdocs.pm/plug) router served by
  [Bandit](https://hexdocs.pm/bandit)
* **Storage:** SQLite via [exqlite](https://hexdocs.pm/exqlite) — a single
  connection owned by a GenServer (`BookApi.Store`)
* **JSON:** [Jason](https://hexdocs.pm/jason)

## Requirements

* Elixir `~> 1.17` (developed on Elixir 1.20 / OTP 29)
* A C toolchain (`make` + a C compiler) — exqlite builds the SQLite NIF from
  source when no prebuilt artefact is available

## Setup and run

```sh
mix deps.get
mix compile

# start the server on http://localhost:4000
mix run --no-halt
```

Or interactively with `iex -S mix`.

### Configuration

Everything is configured through environment variables (see
`config/config.exs`):

| Variable      | Default    | Meaning                       |
|---------------|------------|-------------------------------|
| `PORT`        | `4000`     | HTTP port to listen on        |
| `BOOK_API_DB` | `books.db` | Path of the SQLite file       |

Example:

```sh
PORT=8080 BOOK_API_DB=/tmp/books.db mix run --no-halt
```

The database schema is created automatically on first start, so pointing the
service at a fresh file is all it takes to get going.

## Tests

```sh
mix test
```

The suite (58 tests) covers:

* `BookApi.BookTest` — unit tests for validation and casting
* `BookApi.StoreTest` — unit tests for the SQLite-backed store
* `BookApi.RouterTest` — every endpoint end-to-end through the router
* `BookApi.ServerTest` — a smoke test that boots a real Bandit server and
  talks HTTP over TCP sockets

Each test runs against its own temporary SQLite database, so the suite never
touches `books.db`.

## API

All requests and responses are JSON. Error bodies look like either

```json
{"error": "book not found"}
```

for request-level problems, or

```json
{"errors": {"title": "is required"}}
```

for per-field validation problems.

### `GET /health`

Health check; also pings the database (`SELECT 1`). Returns
`{"status":"ok"}` with 200, or 503 if the database is unreachable.

```sh
curl -i http://localhost:4000/health
```

### `POST /books`

Creates a book. `title` and `author` are required; `year` and `isbn` are
optional. Strings are trimmed; a `year` given as a digit string (e.g.
`"1937"`) is coerced to an integer. Unknown fields are ignored.

```sh
curl -i -X POST http://localhost:4000/books \
  -H 'content-type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'
```

Responds `201 Created` with the stored book (including its `id` and
timestamps) and a `Location: /books/<id>` header. Validation failures
respond `400`.

### `GET /books`

Lists all books as a JSON array, ordered by id. The optional `?author=`
query parameter filters to books whose author contains the given substring
(case-insensitive; LIKE wildcards in the filter are matched literally).

```sh
curl 'http://localhost:4000/books'
curl 'http://localhost:4000/books?author=tolkien'
```

### `GET /books/:id`

Fetches a single book. `404` if it does not exist, `400` if the id is not a
positive integer.

```sh
curl http://localhost:4000/books/1
```

### `PUT /books/:id`

Updates a book. Only the fields present in the body are changed; everything
else keeps its current value (partial updates). `null` clears an optional
field (`year`, `isbn`); `title`/`author` may not be blanked out.

```sh
curl -i -X PUT http://localhost:4000/books/1 \
  -H 'content-type: application/json' \
  -d '{"year":1968}'
```

Responds `200` with the updated book, `404` if the book does not exist,
`400` on validation problems.

### `DELETE /books/:id`

Deletes a book. Responds `204 No Content` on success, `404` if the book does
not exist.

```sh
curl -i -X DELETE http://localhost:4000/books/1
```

### Anything else

Unmatched routes respond `404` with a JSON body. `HEAD` requests are
supported for the GET routes.

## Design notes

* **One owner for the database.** `BookApi.Store` is a GenServer that owns
  the single SQLite connection; every read and write is a `GenServer.call`.
  This serialises access (no write conflicts) and makes the check-then-write
  sequences used by update/delete race-free, since the check and the write
  happen back to back on the same connection.
* **Validation up front.** `BookApi.Book.validate/2` collects *all* field
  errors at once and normalises input (trimming, coercing digit-string
  years), so clients get a complete picture of what is wrong with a request.
* **Parameterised SQL everywhere.** User input never touches SQL text; the
  author filter even escapes `%`, `_` and `\` so LIKE wildcards in filter
  values are matched literally.
* **No framework required.** Plug.Router + Bandit keep the dependency
  surface small — the whole service is a few hundred lines.