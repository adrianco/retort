# Book API

A small REST service for managing a book collection.

- **Language:** Clojure
- **Web stack:** Compojure + Ring (Jetty adapter)
- **Storage:** SQLite via `clojure.java.jdbc` + `sqlite-jdbc` (single file, created on first run)
- **JSON:** cheshire

## Requirements

- Java 11+ (developed and tested on JDK 27)
- Clojure CLI tools — https://clojure.org/guides/getting_started

## Run

```sh
clj -M -m book-api.core
```

The server listens on `http://localhost:3000` by default and stores books in
`books.db` (SQLite) in the working directory. Both are configurable via
environment variables:

| Variable   | Default      | Meaning                    |
|------------|--------------|----------------------------|
| `PORT`     | `3000`       | HTTP port                  |
| `BOOKS_DB` | `books.db`   | Path to the SQLite file    |

Example:

```sh
PORT=8080 BOOKS_DB=/tmp/books.db clj -M -m book-api.core
```

## Test

```sh
clj -M:test
```

Runs the integration suite (ring-mock requests through the full middleware
stack against a fresh temporary SQLite database per test). Exits nonzero on
any failure.

## Endpoints

| Method | Path         | Description                                   |
|--------|--------------|-----------------------------------------------|
| GET    | `/health`    | Health check → `200 {"status":"ok"}`          |
| POST   | `/books`     | Create a book → `201` + `Location` header     |
| GET    | `/books`     | List all books; optional `?author=` filter    |
| GET    | `/books/:id` | Fetch one book                                |
| PUT    | `/books/:id` | Replace a book (full replacement)             |
| DELETE | `/books/:id` | Delete a book → `204`                         |

All responses are JSON. Errors use the shape `{"error": "message"}` with
these status codes:

- `400` — validation failure (missing/blank `title` or `author`, non-integer
  `year`, non-string `isbn`, malformed or non-object JSON body, empty body,
  non-numeric id)
- `404` — unknown book id or unknown route
- `500` — unexpected internal error

### Book fields

| Field  | Type    | Required | Notes                          |
|--------|---------|----------|--------------------------------|
| title  | string  | yes      |                                |
| author | string  | yes      |                                |
| year   | integer | no       | stored as `null` when omitted  |
| isbn   | string  | no       | stored as `null` when omitted  |

`PUT /books/:id` is a **full replacement**: fields omitted from the request
body are reset to `null` (title and author remain required).

`GET /books?author=...` matches authors as a case-insensitive substring;
LIKE wildcards (`%`, `_`) in the filter value are treated literally.

## curl examples

```sh
# health
curl -i http://localhost:3000/health

# create
curl -i -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J. R. R. Tolkien","year":1937,"isbn":"978-0261102217"}'

# list (optionally filtered)
curl -s http://localhost:3000/books
curl -s 'http://localhost:3000/books?author=tolkien'

# read / update / delete
curl -s http://localhost:3000/books/1
curl -i -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J. R. R. Tolkien","year":1937}'
curl -i -X DELETE http://localhost:3000/books/1

# errors
curl -i -X POST http://localhost:3000/books -H 'Content-Type: application/json' -d '{"author":"Nobody"}'
curl -i http://localhost:3000/books/999
```

## Project layout

```
deps.edn
src/book_api/core.clj        ; routing, middleware, Jetty entry point
src/book_api/handlers.clj    ; request handlers + validation
src/book_api/db.clj          ; SQLite access (clojure.java.jdbc)
test/book_api/handlers_test.clj  ; integration tests (ring-mock)
test/book_api/test_runner.clj    ; test entry point (clj -M:test)
```