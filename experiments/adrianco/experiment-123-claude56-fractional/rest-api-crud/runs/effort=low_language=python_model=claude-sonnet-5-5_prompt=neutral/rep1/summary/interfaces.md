# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status: "ok"}` | `app.py:health` |
| POST | /books | `Book` + 201 \| 400 | `app.py:create` |
| GET | /books | `[Book]` (optional `?author=` filter) | `app.py:list_books` |
| GET | /books/{id} | `Book` \| 404 | `app.py:get` |
| PUT | /books/{id} | `Book` \| 404 \| 400 | `app.py:update` |
| DELETE | /books/{id} | 204 \| 404 | `app.py:delete` |

## Library API

- `create_app(db_path=None)` — Flask app factory; DB path from arg, `BOOKS_DB` env, or `books.db`.

## Data schema

`books` table: `id` (int, pk, autoincrement), `title` (text, not null), `author` (text, not null), `year` (int, nullable), `isbn` (text, nullable).
