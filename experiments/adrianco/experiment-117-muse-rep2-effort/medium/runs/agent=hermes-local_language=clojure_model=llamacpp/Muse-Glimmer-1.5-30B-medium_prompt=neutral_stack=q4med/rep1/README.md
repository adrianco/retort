# Book API

REST API for managing a book collection, built with Clojure, Compojure,
Ring/Jetty, and SQLite (via `clojure.java.jdbc` + `sqlite-jdbc`).

## Endpoints

| Method | Path           | Description                                  |
|--------|----------------|----------------------------------------------|
| GET    | `/health`      | Health check — `{"status":"ok"}`            |
| POST   | `/books`       | Create a book (`title`, `author` required; optional `year`, `isbn`) — `201` + `Location` header |
| GET    | `/books`       | List all books; optional `?author=` case-insensitive substring filter |
| GET    | `/books/{id}`  | Get one book — `404` if not found           |
| PUT    | `/books/{id}`  | Replace a book (same validation as POST) — `404` if not found |
| DELETE | `/books/{id}`  | Delete a book — `204` — `404` if not found  |

Errors are JSON: `{"error": "<message>"}`. Validation returns `400`
(missing/blank `title` or `author`, non-integer `year`, non-string `isbn`,
malformed or missing JSON body).

## Setup

Requires the Clojure CLI (`clojure`/`clj`) and a JDK.

```sh
clj -M -m book-api.core
```

The server listens on port `3000` by default, storing data in `books.db`
(created automatically). Override with environment variables:

```sh
PORT=8080 BOOKS_DB=/tmp/books.db clj -M -m book-api.core
```

## Tests

```sh
clj -M:test
```

Runs 6 integration tests (31 assertions) against a fresh temp SQLite file
per test via `ring-mock`.

## Example

```sh
curl -s -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl -s 'localhost:3000/books?author=Herbert'
curl -s localhost:3000/health
```
