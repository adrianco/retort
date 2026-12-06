# Book API

A REST API service for managing a book collection, written in Clojure.

- **HTTP layer:** Ring + Compojure on Jetty 11
- **Storage:** SQLite (via `clojure.java.jdbc` + `org.xerial/sqlite-jdbc`)
- **JSON:** Cheshire
- **Tests:** `clojure.test` + `ring-mock` (integration tests through the real middleware stack)

## Requirements

- JDK 11 or newer (developed and tested on JDK 27)
- [Clojure CLI](https://clojure.org/guides/getting_started) (`clojure`/`clj`)

No other setup is needed — dependencies are resolved automatically from
Maven Central on first run.

## Run

```sh
clj -M -m book-api.core
```

The server starts on port **3000** and stores books in `books.db` (a SQLite
file) in the current working directory. Configuration via environment
variables (or a port argument):

| Setting    | Env var    | Default     | Example                  |
|------------|------------|-------------|--------------------------|
| Port       | `PORT`     | `3000`      | `PORT=8080 clj -M -m book-api.core` |
| Database   | `BOOKS_DB` | `books.db`  | `BOOKS_DB=/tmp/b.db clj -M -m book-api.core` |

The port can also be passed as the first argument: `clj -M -m book-api.core 8080`.

The database schema is created automatically on startup if it does not
exist yet.

## Test

```sh
clj -M:test
```

This runs the integration suite in `test/book_api/handlers_test.clj`.
Each test runs against a fresh temporary SQLite database and exercises
the real Ring middleware stack (body parsing, query-param parsing,
routing, status codes).

## API

All responses are JSON (`Content-Type: application/json; charset=utf-8`).
Errors are reported as `{"error": "<message>"}`.

| Method | Path         | Description                              | Success | Errors        |
|--------|--------------|------------------------------------------|---------|---------------|
| GET    | `/health`    | Health check                            | 200     | —             |
| POST   | `/books`     | Create a book                           | 201     | 400           |
| GET    | `/books`     | List books (optional `?author=` filter) | 200     | —             |
| GET    | `/books/:id` | Get one book                            | 200     | 400, 404      |
| PUT    | `/books/:id` | Replace a book                          | 200     | 400, 404      |
| DELETE | `/books/:id` | Delete a book                           | 204     | 400, 404      |

Unknown paths return a JSON 404.

### Book fields

| Field  | Type    | Required | Notes                                    |
|--------|---------|----------|------------------------------------------|
| title  | string  | yes      | trimmed; blank values are rejected       |
| author | string  | yes      | trimmed; blank values are rejected       |
| year   | integer | no       | must be an integer if present            |
| isbn   | string  | no       |                                          |

`id` is assigned by the database.

### Examples

```sh
# Health check
curl http://localhost:3000/health
# => {"status":"ok"}

# Create a book
curl -X POST http://localhost:3000/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"The Hobbit","author":"J. R. R. Tolkien","year":1937,"isbn":"978-0261103283"}'
# => 201, body: {"id":1,"title":"The Hobbit","author":"J. R. R. Tolkien","year":1937,"isbn":"978-0261103283"}
#    plus a Location: /books/1 header

# List all books
curl http://localhost:3000/books

# Filter by author (case-insensitive substring match)
curl 'http://localhost:3000/books?author=tolkien'

# Get one book
curl http://localhost:3000/books/1

# Update a book (full replacement — title and author are required)
curl -X PUT http://localhost:3000/books/1 \
     -H 'Content-Type: application/json' \
     -d '{"title":"The Hobbit, or There and Back Again","author":"J. R. R. Tolkien","year":1937}'

# Delete a book
curl -X DELETE http://localhost:3000/books/1   # => 204 No Content
```

### Behaviour notes

- **Validation:** `title` and `author` are required and may not be blank;
  `year`, when supplied, must parse as an integer (a JSON string like
  `"1937"` is accepted and stored as an integer). Validation failures
  return 400 with a descriptive `error` message. Malformed JSON bodies
  also return 400 rather than crashing.
- **Author filter:** `GET /books?author=...` matches authors as a
  case-insensitive substring (SQLite `LIKE` semantics); an empty or
  missing filter returns all books.
- **PUT semantics:** PUT replaces the whole record; any field omitted
  from the body is set to null.
- **DELETE semantics:** returns 204 on success, 404 if the book does
  not exist.

## Project structure

```
deps.edn                        Project config and dependencies
src/book_api/core.clj           Entry point: starts Jetty
src/book_api/handlers.clj       Ring/Compojure routes, validation, JSON handling
src/book_api/db.clj             SQLite storage (schema + CRUD)
test/book_api/handlers_test.clj Integration tests (8 tests, 52 assertions)
test/book_api/test_runner.clj   Standalone test entry point (clj -M:test)
```
