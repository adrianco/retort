# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `main.m:route` |
| POST | /books | `Book` (201) / 400 | `main.m:route` |
| GET | /books | `[Book]` (200), optional `?author=` exact filter | `main.m:route` |
| GET | /books/{id} | `Book` (200) / 404 | `main.m:route` |
| PUT | /books/{id} | `Book` (200) / 400 / 404 | `main.m:route` |
| DELETE | /books/{id} | 204 empty / 404 | `main.m:route` |

Unsupported methods on a known path return 405; unknown paths return 404; oversized/invalid requests return 413/400; DB errors return 500. All bodies are JSON; errors are `{"error": "..."}`.

## Data schema

`books` table (SQLite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).

## CLI / config

Env vars: `PORT` (default 8080), `BOOKS_DB` (default `books.sqlite3`).
