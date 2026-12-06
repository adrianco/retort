# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` | `BookRoutes.swift:14` |
| GET | /books | 200 `[Book]` (optional `?author=` substring filter) | `BookRoutes.swift:23` |
| POST | /books | 201 `Book` + `Location` header, 400 on invalid input | `BookRoutes.swift:36` |
| GET | /books/{id} | 200 `Book` / 404 / 400 (non-numeric id) | `BookRoutes.swift:61` |
| PUT | /books/{id} | 200 `Book` (partial update) / 400 / 404 | `BookRoutes.swift:77` |
| DELETE | /books/{id} | 204 / 404 | `BookRoutes.swift:110` |

Errors are returned as a JSON envelope `{"error": "..."}` with status 400/404/500 (`errorResponse(from:)`, `BookRoutes.swift:156`).

## Library API (BookStore)

`create(title:author:year:isbn:) -> Book`, `list(author:) -> [Book]`, `fetch(id:) -> Book?`, `update(id:title:author:year:isbn:) -> Book?`, `delete(id:) -> Bool`.

## Data schema

`books` table (SQLite, GRDB): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
