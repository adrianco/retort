# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookRoutes.swift:makeBookRouter` (inline) |
| POST | /books | `201 Book` + `Location` / `400` | `BookRoutes.swift:handleCreateBook` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `BookRoutes.swift:handleListBooks` |
| GET | /books/{id} | `200 Book` / `404` / `400` | `BookRoutes.swift:handleGetBook` |
| PUT | /books/{id} | `200 Book` / `404` / `400` | `BookRoutes.swift:handleUpdateBook` |
| DELETE | /books/{id} | `204` / `404` / `400` | `BookRoutes.swift:handleDeleteBook` |

Unmatched paths return `404`; a matched path with a wrong method returns `405` with an `Allow` header.

## Library API (BookAPIKit)

- `makeBookRouter(repository:) -> Router`
- `BookRepository(path:)` with `create / list(authorFilter:) / get / update / delete`
- `HTTPServer(router:host:port:)` with `start()`, `stop()`, `port`
- `HTTPParser.parse(_:)` incremental request parser
- `Book`, `BookUpdate`, `UpdateField<T>`, `ValidationError`

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
