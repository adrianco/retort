# Book Collection API

Go (stdlib `net/http`) REST service backed by SQLite (pure-Go `modernc.org/sqlite`, no CGO).

## Run
    go run .            # listens on :8080, DB file books.db
    # env: ADDR=:9000 DB_PATH=/tmp/books.db

## Test
    go test ./...

## Endpoints
| Method | Path | Notes |
|---|---|---|
| POST | /books | body `{title, author, year, isbn}`; title & author required → 201 |
| GET | /books | optional `?author=` (case-insensitive exact match) |
| GET | /books/{id} | 404 if missing |
| PUT | /books/{id} | full update; 200 / 400 / 404 |
| DELETE | /books/{id} | 204 / 404 |
| GET | /health | `{"status":"ok"}` |

Example:

    curl -X POST localhost:8080/books -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
