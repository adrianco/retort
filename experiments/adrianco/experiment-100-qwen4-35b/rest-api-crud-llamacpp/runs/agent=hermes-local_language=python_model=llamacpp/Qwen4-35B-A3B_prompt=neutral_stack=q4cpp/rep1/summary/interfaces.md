# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` 200 | `app.py:health` |
| POST | /books | `Book` 201 \| 400 | `app.py:create_book` |
| GET | /books | `[Book]` 200 (optional `?author=`) | `app.py:list_books` |
| GET | /books/{id} | `Book` 200 \| 404 | `app.py:get_book` |
| PUT | /books/{id} | `Book` 200 \| 400 \| 404 | `app.py:update_book` |
| DELETE | /books/{id} | `""` 204 \| 404 | `app.py:delete_book` |

Errors are returned as JSON `{"error": "<message>"}`; handlers registered for 400/404/405.

## Data schema

`books` table (`app.py:21` SCHEMA): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

`create_app(config=None)` — application factory; accepts a config dict (e.g. `{"DATABASE": path}`). DB path also configurable via `BOOK_API_DB` env var; port via `PORT`.
