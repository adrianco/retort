# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` / 503 | `api.go:health` |
| POST | /books | 201 `Book` + `Location` header / 400 / 413 | `api.go:createBook` |
| GET | /books | 200 `[Book]` (optional `?author=` filter) | `api.go:listBooks` |
| GET | /books/{id} | 200 `Book` / 400 / 404 | `api.go:getBook` |
| PUT | /books/{id} | 200 `Book` / 400 / 404 / 413 | `api.go:updateBook` |
| DELETE | /books/{id} | 204 no body / 400 / 404 | `api.go:deleteBook` |

Unsupported methods on known paths return 405 with an `Allow` header; unknown paths return 404; unexpected failures return 500. All responses are `application/json` except 204.

## Data schema

`books` table (SQLite):
- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `title` TEXT NOT NULL
- `author` TEXT NOT NULL
- `year` INTEGER NOT NULL DEFAULT 0
- `isbn` TEXT NOT NULL DEFAULT ''
- index `idx_books_author` on `author COLLATE NOCASE`

## Library API

- `NewHandler(store *Store) http.Handler` — builds the full router.
- `OpenStore(path string) (*Store, error)` — opens/creates the DB with WAL + busy_timeout, single writer connection.
- `Store` CRUD methods take a `context.Context`; `ErrNotFound` signals a missing row.

## CLI

`bookapi` binary flags: `-addr` (listen address, default `:8080`), `-db` (SQLite file path, default `books.db`).
