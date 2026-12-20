# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status": "ok"}` (200) | `app.py:health` |
| POST | /books | `Book` (201) \| error (400) | `app.py:create_book` |
| GET | /books | `[Book]` (200), optional `?author=` filter | `app.py:list_books` |
| GET | /books/{id} | `Book` (200) \| 404 | `app.py:get_book` |
| PUT | /books/{id} | `Book` (200) \| 400 \| 404 | `app.py:update_book` |
| DELETE | /books/{id} | 204 \| 404 | `app.py:delete_book` |

Unknown routes and disallowed methods return JSON errors via `errorhandler(404)` / `errorhandler(405)`.

## Data schema

`books` table: `id` (int, pk autoincrement), `title` (text, not null), `author` (text, not null), `year` (int, nullable), `isbn` (text, nullable).

## Library API

`create_app(db_path="books.db")` → configured Flask app (also used by tests with a temp DB path). `BookStore` wraps a thread-safe (`RLock`) SQLite connection with `create/list/get/update/delete`.
