# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` 200 | `HTTPServer.swift:BookRouter.handle` |
| GET | /books | `[Book]` 200 (optional `?author=` filter) | `HTTPServer.swift:BookRouter.handle` |
| POST | /books | `Book` 201 / 400 | `HTTPServer.swift:BookRouter.handle` |
| GET | /books/{id} | `Book` 200 / 404 | `HTTPServer.swift:BookRouter.handle` |
| PUT | /books/{id} | `Book` 200 / 400 / 404 | `HTTPServer.swift:BookRouter.handle` |
| DELETE | /books/{id} | 204 / 404 | `HTTPServer.swift:BookRouter.handle` |

## Library API

- `BookStore(path:)` — `create`, `list(author:)`, `get(id:)`, `update(id:_:)`, `delete(id:)`
- `BookInput.validated() -> Result<Book, ValidationError>`
- `HTTPServer(store:host:port:)`, `.start()`

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). SQLite via the system `SQLite3` module; author filter uses `LIKE` with escaped wildcards.
