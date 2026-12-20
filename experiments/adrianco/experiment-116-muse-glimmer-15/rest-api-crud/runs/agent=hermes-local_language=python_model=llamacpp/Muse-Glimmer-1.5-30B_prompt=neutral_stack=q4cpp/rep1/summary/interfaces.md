# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `app.py:BookRequestHandler.do_GET` |
| POST | /books | `201 Book` / `400 {error}` | `app.py:do_POST` |
| GET | /books | `200 [Book]` (optional `?author=` substring, case-insensitive) | `app.py:do_GET` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `app.py:do_GET` |
| PUT | /books/{id} | `200 Book` / `404` / `400` | `app.py:do_PUT` |
| DELETE | /books/{id} | `204` / `404 {error}` | `app.py:do_DELETE` |
| PATCH/HEAD/OPTIONS on known paths | — | `405 {error}` | `app.py:_method_not_allowed_or_not_found` |

## Library API

- `create_server(db_path, host, port) -> ThreadingHTTPServer` — used by tests to launch on port 0.
- `BookStore(db_path)` — `create`, `list_all(author=)`, `get`, `update`, `delete`, `close`. Thread-safe via `RLock`.
- `validate_book(data) -> (clean_dict, error_str)`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT).
