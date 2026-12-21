# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `Router.swift:handle` |
| POST | /books | `201 Book` / `400` | `Router.swift:createBook` |
| GET | /books | `200 [Book]`, optional `?author=` substring filter | `Router.swift:listBooks` |
| GET | /books/{id} | `200 Book` / `404` | `Router.swift:getBook` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `Router.swift:updateBook` |
| DELETE | /books/{id} | `204` / `404` | `Router.swift:deleteBook` |

Unknown paths → 404; wrong method on a known path → 405. Errors are JSON `{"error":"..."}`.

## Library API

- `BookRouter(store:).handle(method:path:query:body:) -> HTTPResponse` — pure request handler, independently testable.
- `BookStore(path:)` — `allBooks()`, `book(id:)`, `create(...)`, `update(...)`, `delete(id:)`.
- `BookValidation.validate(_:) -> Result<...>` — trims and enforces required title/author, year range 0–9999.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Backed by system `SQLite3`.
