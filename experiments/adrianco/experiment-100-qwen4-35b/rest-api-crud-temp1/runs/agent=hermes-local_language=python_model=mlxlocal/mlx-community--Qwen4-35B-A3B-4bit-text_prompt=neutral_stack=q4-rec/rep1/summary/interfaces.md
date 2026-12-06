# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status: healthy}` | `app.py:health_check` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `app.py:get_books` |
| POST | /books | `201 Book` \| `400` | `app.py:create_book` |
| GET | /books/{id} | `200 Book` \| `404` | `app.py:get_book` |
| PUT | /books/{id} | `200 Book` \| `404` \| `400` | `app.py:update_book` |
| DELETE | /books/{id} | `204` \| `404` | `app.py:delete_book` |

## Data schema

`books` table: `id` (int, pk autoincrement), `title` (text, not null), `author` (text, not null), `year` (int), `isbn` (text), `created_at` (timestamp), `updated_at` (timestamp).

## CLI commands

(none)

## Library API

(none — single application module)
