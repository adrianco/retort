# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `app.py:do_GET` |
| GET | /books | `[Book]` (200); `?author=` substring filter, case-insensitive | `app.py:do_GET` → `BookStore.list` |
| POST | /books | `Book` (201) / `{"error"}` (400) | `app.py:do_POST` → `BookStore.create` |
| GET | /books/{id} | `Book` (200) / `{"error"}` (404) | `app.py:do_GET` → `BookStore.get` |
| PUT | /books/{id} | `Book` (200) / 400 / 404 | `app.py:do_PUT` → `BookStore.update` |
| DELETE | /books/{id} | no content (204) / 404 | `app.py:do_DELETE` → `BookStore.delete` |
| PATCH | /books/{id} | `{"error"}` (405) | `app.py:do_PATCH` |

## Library API

- `create_server(db_path, host, port)` — builds (does not start) a `ThreadingHTTPServer` with a fresh `BookStore` attached as `server.store`.
- `BookStore` — thread-safe SQLite store: `create`, `list`, `get`, `update`, `delete`, `close`.
- `validate_book(data)` — returns `(cleaned, error)`; enforces non-empty `title`/`author`, optional int `year` (0–9999), optional str `isbn`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
