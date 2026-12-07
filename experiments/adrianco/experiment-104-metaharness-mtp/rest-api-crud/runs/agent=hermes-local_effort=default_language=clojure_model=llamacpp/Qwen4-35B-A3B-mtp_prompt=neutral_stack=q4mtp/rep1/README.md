# Book Collection REST API

A REST API for managing a book collection, built with Clojure (Compojure/Ring
on Jetty) and stored in SQLite.

## Requirements

- Java 11 or newer (developed and tested on JDK 27)
- [Clojure CLI](https://clojure.org/guides/getting_started)

All dependencies (Clojure, Compojure, Ring, Jetty, Cheshire,
clojure.java.jdbc, sqlite-jdbc) are resolved from Maven Central on first
run; no other setup is needed.

## Run

```sh
clj -M -m book-api.core
```

The server listens on `http://localhost:3000` and stores books in `./books.db`
(a SQLite file created on first write).

Environment variables:

| Variable  | Default    | Meaning                |
|-----------|------------|------------------------|
| `PORT`    | `3000`     | listen port            |
| `BOOKS_DB`| `books.db` | path to the SQLite file|

Example:

```sh
PORT=8080 BOOKS_DB=/tmp/books.db clj -M -m book-api.core
```

## Test

```sh
clj -M:test
```

Runs the integration suite (9 tests / 58 assertions) against the full Ring
app — routes plus all middleware — using a fresh temporary SQLite database
per test. The runner exits nonzero if anything fails or errors.

## API

| Method | Path         | Description                                   | Success              |
|--------|--------------|-----------------------------------------------|----------------------|
| GET    | `/health`    | Health check                                  | `200 {"status":"ok"}`|
| POST   | `/books`     | Create a book                                 | `201` + `Location`   |
| GET    | `/books`     | List all books (`?author=` filter, optional)  | `200` JSON array     |
| GET    | `/books/{id}`| Fetch one book                                | `200`                |
| PUT    | `/books/{id}`| Replace a book                                | `200`                |
| DELETE | `/books/{id}`| Delete a book                                 | `204`                |

Book shape:

```json
{"id": 1, "title": "The Hobbit", "author": "J.R.R. Tolkien", "year": 1937, "isbn": "978-0261103283"}
```

Errors are always JSON: `{"error": "message"}` with a 4xx/5xx status.

### Validation rules

- `title` and `author` are required and must be non-blank.
- `year` must be an integer when present; omitted (or `null`) means no year.
- `isbn` is optional and stored as given.
- `PUT` is a **full replacement**: fields omitted from the body are set to
  `null`.
- Malformed JSON, a JSON non-object body, or an empty body on POST/PUT →
  `400`. Send `Content-Type: application/json` (urlencoded form bodies are
  also accepted as a convenience).
- A non-numeric `{id}` → `400`; an unknown `{id}` → `404`; unknown routes →
  JSON `404`.
- `?author=` matches as a case-insensitive substring; `%`/`_` in the filter
  value are treated literally, not as SQL wildcards.

### curl examples

```sh
curl -s localhost:3000/health

# create
curl -s -i -X POST localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'

# list / filter
curl -s localhost:3000/books
curl -s 'localhost:3000/books?author=tolkien'

# read / replace / delete
curl -s localhost:3000/books/1
curl -s -X PUT localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit (revised)","author":"J.R.R. Tolkien"}'
curl -s -i -X DELETE localhost:3000/books/1
```

## Project layout

```
deps.edn                          dependencies and clj aliases
src/book_api/core.clj             Ring app, middleware, routes, Jetty entry point
src/book_api/handlers.clj         request handlers and input validation
src/book_api/db.clj               SQLite access (clojure.java.jdbc)
test/book_api/handlers_test.clj   integration tests (ring-mock + temp SQLite DBs)
test/book_api/test_runner.clj     test entry point (nonzero exit on failure)
```

## Design notes

- **Middleware order matters.** `wrap-params` must run *before*
  `wrap-keyword-params` so `:params` is populated before it is keywordized;
  JSON body parsing sits closest to the routes so it sees the finished
  request. Unexpected exceptions are caught by a small custom middleware
  (ring-core ships none) that logs the stack trace to stderr and returns a
  JSON 500.
- **SQLite rowids are per-connection.** `last_insert_rowid()` is read on the
  same transaction connection that performed the insert.
- **The author filter is injection-safe.** `LIKE` wildcards (`%`, `_`, `\`)
  in user input are escaped and matched with an explicit `ESCAPE` clause, so
  filters behave as literal substring searches.