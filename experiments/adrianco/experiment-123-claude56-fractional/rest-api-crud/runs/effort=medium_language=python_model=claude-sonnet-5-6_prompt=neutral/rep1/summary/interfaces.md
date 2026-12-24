# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` (200, or 503 if DB ping fails) | `app.py:_route` |
| POST | /books | `Book` (201) | `app.py:_route` → `BookStore.create` |
| GET | /books | `[Book]` (200); `?author=` filters (case-insensitive, ASCII) | `app.py:_route` → `BookStore.list` |
| GET | /books/{id} | `Book \| 404` | `app.py:_route` → `BookStore.get` |
| PUT | /books/{id} | `Book \| 404` (whole-record replace) | `app.py:_route` → `BookStore.update` |
| DELETE | /books/{id} | 204 \| 404 | `app.py:_route` → `BookStore.delete` |

Unsupported methods on a known path return 405 with an `Allow` header; unknown
methods return 501; all errors are JSON `{"error": "..."}`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## CLI commands

(none — `python app.py` starts the server; HOST/PORT/BOOKS_DB env vars configure it)

## Library API

`create_server(host, port, db_path) -> ThreadingHTTPServer`; `BookStore` (create/list/get/update/delete/ping).
