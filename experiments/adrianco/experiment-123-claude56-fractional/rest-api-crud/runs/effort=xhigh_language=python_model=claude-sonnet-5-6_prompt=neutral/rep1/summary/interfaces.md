# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{status}` \| 503 | `app.py:BookAPI.health` |
| POST | /books | 201 `Book` + `Location` \| 400 \| 413 | `app.py:BookAPI.create_book` |
| GET | /books | 200 `[Book]` (optional `?author=`) | `app.py:BookAPI.list_books` |
| GET | /books/{id} | 200 `Book` \| 404 | `app.py:BookAPI.get_book` |
| PUT | /books/{id} | 200 `Book` \| 400 \| 404 | `app.py:BookAPI.update_book` |
| DELETE | /books/{id} | 204 (empty) \| 404 | `app.py:BookAPI.delete_book` |

Unknown paths → 404; unsupported methods → 405 with an `Allow` header; unhandled errors → 500. All bodies JSON.

## CLI

`python server.py [--host H] [--port P] [--db FILE]` — env fallbacks `HOST`, `PORT`, `BOOKS_DB`.

## Library API

`app.create_app(db_path=None)` returns a standard WSGI callable (`BookAPI`).

## Data schema

`books` table: `id` (int pk autoincrement), `title` (text not null), `author` (text not null), `year` (int, nullable), `isbn` (text, nullable).
