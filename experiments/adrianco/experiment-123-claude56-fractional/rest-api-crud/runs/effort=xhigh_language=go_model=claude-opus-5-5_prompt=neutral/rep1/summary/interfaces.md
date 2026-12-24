# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status,database}` \| `503` | `handlers.go:handleHealth` |
| POST | /books | `201 Book` (+ `Location`) \| `400` | `handlers.go:handleCreateBook` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `handlers.go:handleListBooks` |
| GET | /books/{id} | `200 Book` \| `404` | `handlers.go:handleGetBook` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `handlers.go:handleUpdateBook` |
| DELETE | /books/{id} | `204` \| `404` | `handlers.go:handleDeleteBook` |

Unsupported methods on known paths return `405` with an `Allow` header; unknown paths return `404`. All responses (including errors) are JSON.

## CLI flags

`bookapi [-addr :8080] [-db books.db|:memory:]` — also reads `ADDR`/`PORT`/`DB_PATH` env vars.

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL, non-empty), `author` (TEXT NOT NULL, non-empty), `year` (INTEGER nullable), `isbn` (TEXT NOT NULL DEFAULT ''), `created_at` (TEXT), `updated_at` (TEXT). Case-insensitive index on `author`.
