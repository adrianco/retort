# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status: "ok"}` | `routes.py:health` |
| GET | /books | `200 [Book]` (optional `?author=` exact-match filter) | `routes.py:list_books` |
| GET | /books/{id} | `200 Book \| 404` | `routes.py:get_book` |
| POST | /books | `201 Book \| 400` | `routes.py:create_book` |
| PUT | /books/{id} | `200 Book \| 400 \| 404` (partial update) | `routes.py:update_book` |
| DELETE | /books/{id} | `200 Book \| 404` | `routes.py:delete_book` |

All responses are JSON. Framework-level errors (404/405) and unexpected
exceptions are rendered as JSON via app-level error handlers.

## Library API

- `book_api.create_app(database=None) -> Flask` — application factory.

## Data schema

`books` table: `id` (int, pk, autoincrement), `title` (text, not null),
`author` (text, not null), `year` (int, nullable), `isbn` (text, nullable).
Index `idx_books_author` on `author`.
