# Book API

A REST API service for managing a book collection, built in Clojure with
Compojure/Ring and SQLite storage.

## Stack

- Clojure 1.12 (deps.edn, no Leiningen needed)
- Compojure 1.7 + Ring 1.12 (Jetty 11 adapter)
- Cheshire for JSON
- clojure.java.jdbc + sqlite-jdbc for persistence
- ring-mock for tests

## Requirements

- JDK 11+ (developed and verified on JDK 27)
- Clojure CLI (`clj`) — https://clojure.org/guides/getting_started

Dependencies are resolved from Maven Central (or a populated local
`~/.m2` cache).

## Run

```sh
clj -M -m book-api.core
```

The server listens on http://localhost:3000 by default. Environment
variables:

- `PORT` — port to bind (default `3000`)
- `BOOKS_DB` — SQLite file path (default `books.db` in the working
  directory). The table is created automatically on startup.

Example:

```sh
PORT=8080 BOOKS_DB=/tmp/my-books.db clj -M -m book-api.core
```

## Test

```sh
clj -M:test
```

Runs 17 unit/integration tests (100 assertions) covering the SQLite
layer directly and the full HTTP app through ring-mock: CRUD,
validation, the author filter, status codes and JSON error bodies.
Each test gets a fresh temporary database. The runner exits non-zero
if anything fails, so it is CI-friendly.

## Endpoints

All responses are JSON. Errors are `{"error": "<message>"}`.

| Method | Path        | Description                                | Success |
|--------|-------------|--------------------------------------------|---------|
| GET    | `/health`   | Health check                               | 200     |
| GET    | `/books`    | List all books (`?author=` substring filter) | 200   |
| POST   | `/books`    | Create a book                              | 201 + `Location` |
| GET    | `/books/:id`| Fetch one book                             | 200     |
| PUT    | `/books/:id`| Replace a book (full replacement)          | 200     |
| DELETE | `/books/:id`| Delete a book                              | 204     |

Anything else returns 404 with a JSON error body.

### curl examples

```sh
# health
curl http://localhost:3000/health

# create
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list (optionally filter by author, case-insensitive substring)
curl http://localhost:3000/books
curl 'http://localhost:3000/books?author=herbert'

# read / update / delete
curl http://localhost:3000/books/1
curl -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE http://localhost:3000/books/1
```

## Validation rules

- `title` and `author` are required and must be non-blank strings
  (400 otherwise).
- `year`, when present, must be an integer (400 otherwise).
- `isbn` is an optional string.
- Malformed JSON bodies, non-object JSON bodies, and non-numeric `:id`
  path segments return 400.
- `PUT` is a **full replacement**: fields omitted from the request body
  are set to `null`.
- Unknown book ids return 404 (on GET/PUT/DELETE).

## Design notes

- `book-api.core/app` is a plain Ring handler with the database injected,
  so tests exercise the real routing/middleware stack against a temp
  SQLite file instead of a mock store.
- Middleware order matters: `wrap-params` (fills string-keyed params)
  runs before `wrap-keyword-params` (keywordizes them); the JSON body
  parser sits closest to the routes and merges decoded bodies into
  `:params`.
- The author filter escapes SQLite `LIKE` wildcards (`%`, `_`, `\`) so
  user input matches literally; matching is a case-insensitive
  substring (SQLite `LIKE` semantics for ASCII).
- Inserts and their `last_insert_rowid()` lookup share one connection
  (rowids are per-connection in SQLite).

## Project layout

```
deps.edn                     dependency manifest + :test alias
src/book_api/core.clj        Ring app, routes, middleware, -main
src/book_api/handlers.clj    request handlers + validation
src/book_api/db.clj          SQLite persistence
test/book_api/               unit + integration tests and runner
```
