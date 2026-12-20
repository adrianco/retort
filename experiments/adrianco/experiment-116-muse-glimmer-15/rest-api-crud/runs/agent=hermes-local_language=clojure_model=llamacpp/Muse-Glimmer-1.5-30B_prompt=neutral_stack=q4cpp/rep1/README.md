# Book API

REST API for managing a book collection, built with Clojure, Compojure,
Ring/Jetty, Cheshire (JSON), and SQLite via `clojure.java.jdbc` +
`org.xerial/sqlite-jdbc`. Data persists in a SQLite file (`books.db` by
default).

## Requirements

- Java 17+ (verified on JDK 27)
- Clojure CLI (`clojure` / `clj`)

## Run

```sh
clj -M -m book-api.core
```

Environment variables:

| Var | Default | Description |
|-----|---------|-------------|
| `PORT` | `3000` | HTTP port |
| `BOOKS_DB` | `books.db` | SQLite database file path |

Example:

```sh
PORT=8080 BOOKS_DB=./books.db clj -M -m book-api.core
```

## Test

```sh
clj -M:test
```

Runs integration tests against the Ring handler with a fresh temporary
SQLite database per test (health, CRUD, validation, author filter,
404/400 handling).

## API

All responses are JSON; errors are `{"error": "<message>"}`.

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/health` | Health check — `{"status":"ok"}` |
| `POST` | `/books` | Create a book. Body: `{"title","author","year","isbn"}`. `title` and `author` required. Returns `201` with `Location` header. |
| `GET` | `/books` | List all books. Optional `?author=` substring filter (case-insensitive). |
| `GET` | `/books/{id}` | Get one book, or `404`. |
| `PUT` | `/books/{id}` | Full replacement of a book (same validation as create). |
| `DELETE` | `/books/{id}` | Delete a book. Returns `204` with no body, or `404`. |

Invalid input (missing/blank `title`/`author`, non-integer `year`,
malformed JSON, non-object body) returns `400`.

## Examples

```sh
curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl 'localhost:3000/books?author=herbert'
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl -X DELETE localhost:3000/books/1
curl localhost:3000/health
```
