# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` 200 / 503 | `app.py:health` |
| POST | /books | `Book` 201 (+ Location) / 400 / 415 | `app.py:create_book` |
| GET | /books | `[Book]` 200 (`?author=` substring, case-insensitive filter) | `app.py:list_books` |
| GET | /books/{id} | `Book` 200 / 404 | `app.py:get_book` |
| PUT | /books/{id} | `Book` 200 / 400 / 404 / 415 | `app.py:update_book` |
| DELETE | /books/{id} | 204 / 404 | `app.py:delete_book` |

All errors are JSON `{"error": ...}` (validation adds a per-field `details` object);
405 responses keep the `Allow` header. Oversized integer ids are rejected as 404.

## Data schema

`books` table (SQLite): `id` (int, pk, autoincrement), `title` (text, not null),
`author` (text, not null), `year` (int, nullable), `isbn` (text, nullable).

## Library API

`create_app(database=None)` — app factory; `DATABASE` falls back to `$BOOKS_DB`
then `books.db`. A `casefold` SQL function is registered for Unicode-aware filtering.
