# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status, timestamp}` 200 | `app.py:health_check` |
| GET | /books | `[Book]` 200 (optional `?author=` substring, case-insensitive) | `app.py:get_books` |
| GET | /books/{id} | `Book` 200 \| 404 | `app.py:get_book` |
| POST | /books | `Book` 201 \| 400 \| 415 | `app.py:create_book` |
| PUT | /books/{id} | `Book` 200 \| 400 \| 404 \| 415 | `app.py:update_book` |
| DELETE | /books/{id} | `{message}` 200 \| 404 | `app.py:delete_book` |

## Data schema

`books` table: id (int, pk), title (str, not null), author (str, not null), year (int, nullable), isbn (str, nullable), created_at (datetime).

## Library API

`create_app(config=None, db_instance=None)` — application factory; accepts config overrides and an injectable SQLAlchemy instance (used by tests for isolated per-test DBs).
