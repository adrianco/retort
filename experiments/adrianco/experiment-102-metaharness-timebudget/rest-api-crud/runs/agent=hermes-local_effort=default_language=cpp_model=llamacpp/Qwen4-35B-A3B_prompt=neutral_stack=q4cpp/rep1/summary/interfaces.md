# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `api.cpp` /health lambda |
| POST | /books | `201 Book` + `Location` header, `400` on invalid | `api.cpp` POST /books lambda |
| GET | /books | `200 [Book]` (optional `?author=` case-insensitive filter) | `api.cpp` GET /books lambda |
| GET | /books/:id | `200 Book` \| `404` \| `400` (malformed id) | `api.cpp` GET /books/:id lambda |
| PUT | /books/:id | `200 Book` \| `404` \| `400` (empty/invalid body) | `api.cpp` PUT /books/:id lambda |
| DELETE | /books/:id | `204` \| `404` \| `400` (malformed id) | `api.cpp` DELETE /books/:id lambda |

Unsupported methods on known paths return `405` with a JSON error (explicit `method_not_allowed` handlers); unmatched routes and server errors are rewritten to JSON via `set_error_handler`.

## Library API

- `bookapi::Store` — `create`, `get`, `list(author_filter)`, `update(id, BookInput)`, `remove`; thread-safe via internal mutex.
- `bookapi::Api` — `register_routes(httplib::Server&)`.

## Data schema

`books` table (SQLite):

| Column | Type | Notes |
|--------|------|-------|
| id | INTEGER | PRIMARY KEY AUTOINCREMENT |
| title | TEXT | NOT NULL |
| author | TEXT | NOT NULL |
| year | INTEGER | nullable → JSON null |
| isbn | TEXT | nullable → JSON null |

`PRAGMA busy_timeout=5000`, `PRAGMA foreign_keys=ON`.

## CLI

`book-api [--host/-H addr] [--port/-p port] [--db/-d path] [--help/-h]` (defaults `0.0.0.0:8080`, `books.db`).
