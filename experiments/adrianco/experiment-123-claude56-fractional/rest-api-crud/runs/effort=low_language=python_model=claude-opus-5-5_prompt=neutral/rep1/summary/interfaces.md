# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status}` | `app.py:health` |
| POST | /books | `201 Book` / `400 {errors}` | `app.py:create_book` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `app.py:list_books` |
| GET | /books/{id} | `200 Book` / `404` | `app.py:get_book` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `app.py:update_book` |
| DELETE | /books/{id} | `204` / `404` | `app.py:delete_book` |

## Data schema

`books` table: id (INTEGER pk, autoincrement), title (TEXT not null), author (TEXT not null), year (INTEGER), isbn (TEXT).

## Library API

`create_app(db_path=None)` — Flask app factory; DB path from arg, `BOOKS_DB` env, or `books.db`.
`validate(data, partial=False)` — returns a list of validation error strings.
