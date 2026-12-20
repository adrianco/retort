# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` 200 | `http_server.cpp:handle` |
| POST | /books | `Book` 201 / 400 | `http_server.cpp:handle` |
| GET | /books | `[Book]` 200 (optional `?author=` substring filter) | `http_server.cpp:handle` |
| GET | /books/{id} | `Book` 200 / 404 | `http_server.cpp:handle` |
| PUT | /books/{id} | `Book` 200 / 400 / 404 | `http_server.cpp:handle` |
| DELETE | /books/{id} | 204 / 404 | `http_server.cpp:handle` |

Error bodies are JSON `{"error":"..."}`. Unknown method on a known path → 405; unknown path → 404.

## Library API

- `BookStore(path)` — `create`, `list(author_filter)`, `find(id)`, `update(id, book)`, `remove(id)` (mutex-serialized, SQLite-backed).
- `HttpServer(store, host, port)` — `run()` (blocking), `stop()` (thread-safe).
- `json::parse` / `json::stringify` / `json::Value` — minimal JSON codec.

## CLI commands

`book_api [--host 127.0.0.1] [--port 8080] [--db books.db]`; `PORT` env overrides `--port`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). WAL journal mode, 5s busy timeout.
