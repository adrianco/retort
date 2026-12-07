# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookAPIApp.swift:handle` (health branch) |
| POST | /books | `201 Book` + `Location` header / `400` | `BookAPIApp.swift:createBook` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `BookAPIApp.swift:listBooks` |
| GET | /books/{id} | `200 Book` / `404` | `BookAPIApp.swift:getBook` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `BookAPIApp.swift:updateBook` |
| DELETE | /books/{id} | `204` / `404` | `BookAPIApp.swift:deleteBook` |

Unmatched paths return `404`; wrong method on a known path returns `405` with an `Allow` header.

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Index `idx_books_author` on `author`.

## Library API

- `BookStore`: `create(title:author:year:isbn:)`, `list(authorFilter:)`, `get(id:)`, `update(id:values:)`, `delete(id:)`.
- `HTTPServer`: `start(port:)`, `stop()`, `boundPort`, `isRunning`.
- `BookAPIApp`: `handle(_:) -> HTTPResponse`.

## CLI commands

`BookAPI [port] [databasePath]` — positional args override `PORT` / `BOOKS_DB` env vars.
