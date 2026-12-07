# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `api.c:handle_health` |
| GET | /books | `200 [Book]` (optional `?author=` filter, case-insensitive) | `api.c:handle_list` |
| POST | /books | `201 Book` + `Location: /books/{id}` (400 on validation error) | `api.c:handle_create` |
| GET | /books/{id} | `200 Book \| 404` (400 on non-numeric id) | `api.c:handle_get` |
| PUT | /books/{id} | `200 Book \| 404` (full replacement; 400 on validation error) | `api.c:handle_update` |
| DELETE | /books/{id} | `204 \| 404` | `api.c:handle_delete` |

Wrong method on a known path returns `405` with an `Allow` header; unknown paths return `404`.

## Data schema

`books` table (SQLite): `id` INTEGER PRIMARY KEY AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).

## CLI

`bookserver [--port N] [--host ADDR] [--db PATH] [--help]` — also honours `$BOOKS_PORT`, `$BOOKS_HOST`, `$BOOKS_DB`. Defaults: 127.0.0.1:8080, `books.db`.

## Validation

`title` and `author` are required, must be JSON strings, and must be non-blank. `year` (if present) must be an integer; `isbn` (if present) must be a string. Invalid/empty/non-object bodies → 400.
