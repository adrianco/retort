# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `books_api.py:BooksApp.health` |
| POST | /books | `Book` (201) / 422 / 400 | `books_api.py:BooksApp.create` |
| GET | /books | `[Book]` (200), `?author=` filter | `books_api.py:BooksApp.list` |
| GET | /books/{id} | `Book` (200) / 404 | `books_api.py:BooksApp.get` |
| PUT | /books/{id} | `Book` (200) / 422 / 404 | `books_api.py:BooksApp.update` |
| DELETE | /books/{id} | (204) / 404 | `books_api.py:BooksApp.delete` |

Unknown routes → 404; wrong method on a known path → 405 with `Allow` header;
oversized body → 413; malformed/non-object JSON → 400.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

`BooksApp(db_path)` — WSGI callable; `serve(host, port, db_path, quiet)` —
returns a `wsgiref` server; `validate(data, partial)` — payload validation.
