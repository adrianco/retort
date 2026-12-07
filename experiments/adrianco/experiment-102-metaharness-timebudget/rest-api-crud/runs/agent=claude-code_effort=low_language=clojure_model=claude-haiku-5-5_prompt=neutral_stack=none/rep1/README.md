# Book Collection API

A REST API for managing a book collection, written in Clojure with Ring/Compojure,
Jetty, and SQLite (via next.jdbc).

## Prerequisites

- Java 17+ (tested with JDK 27)
- Clojure CLI (`clojure`/`clj`) 1.11+

## Run

```sh
clojure -M:run            # defaults: PORT=3000, DB_PATH=books.db
PORT=8080 DB_PATH=/tmp/books.db clojure -M:run
```

## Test

```sh
clojure -X:test
```

## Endpoints

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| POST   | /books        | Create a book                                | 201     |
| GET    | /books        | List books; optional `?author=` exact filter | 200     |
| GET    | /books/{id}   | Get a book                                   | 200     |
| PUT    | /books/{id}   | Replace a book's fields                      | 200     |
| DELETE | /books/{id}   | Delete a book                                | 204     |
| GET    | /health       | Health check (verifies DB connectivity)      | 200     |

Book fields: `title` (required, non-blank string), `author` (required, non-blank string),
`year` (optional integer 0–9999), `isbn` (optional string).

Errors return JSON `{"error": "..."}`; validation failures return 400 with
`{"error": "validation failed", "details": {field: message}}`. Unknown ids return 404.

## Example

```sh
curl -i -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
curl 'localhost:3000/books?author=Frank%20Herbert'
```
