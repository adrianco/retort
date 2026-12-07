# Book Collection API

A small REST API for managing a book collection, written in Clojure.

- **HTTP**: Compojure routes + Ring middleware, served by Jetty (`ring-jetty-adapter`)
- **Storage**: SQLite via `org.xerial/sqlite-jdbc` + `clojure.java.jdbc`
- **JSON**: Cheshire
- **Tests**: `clojure.test` + `ring-mock` (full-app integration tests against a fresh temp SQLite file per test)

## Requirements

- Java 11+ (developed and tested on JDK 27)
- [Clojure CLI](https://clojure.org/guides/getting_started) (`clj`)

All dependencies are resolved from Maven Central (or a local `~/.m2` cache).

## Run

```sh
clj -M -m book-api.core
```

The server listens on <http://localhost:3000> and stores data in a SQLite
file `books.db` in the working directory. Both are configurable via env
vars:

```sh
PORT=8080 BOOKS_DB=/tmp/my-books.db clj -M -m book-api.core
```

The database schema is created automatically on startup.

## Test

```sh
clj -M:test
```

Runs the integration test suite (health, full CRUD, validation, author
filter, error cases). Exits non-zero on failure.

## Endpoints

| Method | Path         | Description                          | Success status |
|--------|--------------|--------------------------------------|----------------|
| GET    | `/health`    | Health check                         | 200            |
| POST   | `/books`     | Create a book                        | 201 + `Location` |
| GET    | `/books`     | List all books (`?author=` filter)   | 200            |
| GET    | `/books/:id` | Get one book                         | 200            |
| PUT    | `/books/:id` | Replace a book                       | 200            |
| DELETE | `/books/:id` | Delete a book                        | 204            |

Book JSON shape:

```json
{"id": 1, "title": "The Hobbit", "author": "J.R.R. Tolkien", "year": 1937, "isbn": "978-0261103283"}
```

### Example session

```sh
# health
curl -i http://localhost:3000/health

# create
curl -i -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'

# list / filter by author (case-insensitive substring match)
curl http://localhost:3000/books
curl 'http://localhost:3000/books?author=tolkien'

# read / update / delete
curl http://localhost:3000/books/1
curl -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit, Revised","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'
curl -i -X DELETE http://localhost:3000/books/1
```

## Behaviour notes

- **Validation**: `title` and `author` are required non-empty strings.
  `year` must be an integer and `isbn` a string when present (both
  optional). Malformed JSON bodies get a 400.
- **PUT is a full replacement**: fields omitted from the request body are
  set to `null` (not left unchanged).
- **Author filter**: `GET /books?author=...` does a case-insensitive
  substring match on the author; LIKE wildcards (`%`, `_`) in the filter
  value are escaped and matched literally.
- **Errors** are always JSON: `{"error": "message"}` with 400 (bad input),
  404 (not found / unknown route) or 500 (unexpected) status codes.
- **IDs** are auto-increment integers; non-numeric ids get a 400.

## Project layout

```
deps.edn                        deps + :test alias
src/book_api/core.clj           routes, middleware stack, Jetty -main
src/book_api/handlers.clj       request handlers, validation, JSON plumbing
src/book_api/db.clj             SQLite schema + queries
test/book_api/handlers_test.clj integration tests (ring-mock + temp SQLite)
test/book_api/test_runner.clj   test entry point (clj -M:test)
```