# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status": "ok"}` | `app.py:health` |
| POST | /books | `201 Book` / `400 {error}` | `app.py:create_book` |
| GET | /books | `200 [Book]` (optional `?author=` case-insensitive LIKE filter) | `app.py:list_books` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `app.py:get_book` |
| PUT | /books/{id} | `200 Book` / `400` / `404` (full or partial, merged-record validation) | `app.py:update_book` |
| DELETE | /books/{id} | `204` / `404 {error}` | `app.py:delete_book` |

Error handlers registered for 400/404/405 returning JSON bodies.

## Data schema

`books` table (SQLite): `id` (int, pk autoincrement), `title` (text, not null), `author` (text, not null), `year` (int, nullable), `isbn` (text, nullable).

## Library API

`create_app(db_path=None)` — app factory; `db_path` defaults to `$BOOKS_DB` or `books.db`. Tests instantiate it against isolated temp DBs.
