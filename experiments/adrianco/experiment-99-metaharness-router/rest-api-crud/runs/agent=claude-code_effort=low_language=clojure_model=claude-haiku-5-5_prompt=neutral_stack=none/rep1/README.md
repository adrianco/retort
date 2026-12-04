# Books API

A JSON REST API for managing a book collection, written in Clojure with
Ring + Compojure (HTTP), next.jdbc (data access) and SQLite (storage).

## Prerequisites

- Java 11+ (tested with OpenJDK 27)
- [Clojure CLI](https://clojure.org/guides/install_clojure) 1.11+

Dependencies are resolved automatically from Maven Central on first run.

## Run

```sh
clojure -M:run
```

The server listens on port `3000` and stores data in `books.db` in the working
directory. Both are configurable:

```sh
PORT=8080 BOOKS_DB=/tmp/library.db clojure -M:run
```

The database table is created on startup if it does not exist.

## Test

```sh
clojure -M:test
```

Each test runs against its own temporary SQLite file. The suite exits with
status `0` on success and `1` on any failure.

## API

All responses are `application/json`. Errors have the shape `{"error": "..."}`;
validation failures also include `"details"` with one message per problem.

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| POST   | `/books`      | Create a book                                | 201     |
| GET    | `/books`      | List books; optional `?author=` filter       | 200     |
| GET    | `/books/{id}` | Get one book                                 | 200     |
| PUT    | `/books/{id}` | Replace a book (full update, same body as POST) | 200  |
| DELETE | `/books/{id}` | Delete a book                                | 204     |
| GET    | `/health`     | Health check (verifies DB connectivity)      | 200     |

### Book fields

| Field    | Type    | Required | Notes                               |
|----------|---------|----------|-------------------------------------|
| `title`  | string  | yes      | Non-blank; whitespace is trimmed    |
| `author` | string  | yes      | Non-blank; whitespace is trimmed    |
| `year`   | integer | no       | Publication year                    |
| `isbn`   | string  | no       | Stored as given (trimmed)           |

`GET /books?author=` matches author names case-insensitively, e.g.
`?author=frank%20herbert` returns books by Frank Herbert.

### Status codes

- `400` — malformed JSON, missing/blank `title` or `author`, non-integer `year`,
  or a non-integer `{id}`
- `404` — unknown book id or unknown route
- `503` — `/health` when the database is unreachable

### Examples

```sh
curl -i -X POST localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

curl localhost:3000/books?author=Frank%20Herbert
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -i -X DELETE localhost:3000/books/1
curl localhost:3000/health
```

## Layout

```
deps.edn                  dependencies and aliases (:run, :test)
src/books/core.clj        entry point (-main), reads PORT and BOOKS_DB
src/books/app.clj         Ring handler and routes
src/books/db.clj         SQLite schema and queries
src/books/validation.clj  input validation and normalisation
test/books/api_test.clj   integration tests (HTTP handler + real SQLite)
test/books/test_runner.clj  test entry point used by `clojure -M:test`
```
