# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `health_handler:init/2` |
| POST | /books | `201` created book + `Location` header, `400` on invalid body | `books_handler:handle_collection` |
| GET | /books | `200 [Book]` (optional `?author=` case-insensitive substring filter) | `books_handler:handle_collection` |
| GET | /books/{id} | `200 Book` / `404` / `400` non-integer id | `books_handler:handle_single` |
| PUT | /books/{id} | `200 Book` (full replace) / `404` / `400` | `books_handler:handle_single` |
| DELETE | /books/{id} | `204` empty body / `404` | `books_handler:handle_single` |

Unsupported methods on a known path return `405`.

## Data schema

Mnesia `book` table (disc_copies, type set): `id` (int, key), `title` (binary), `author` (binary), `year` (int, optional), `isbn` (binary, optional). An ETS counter `books_id_counter` allocates monotonic ids. JSON responses omit `year`/`isbn` when unset.

## Library API

`books_store` exports the CRUD + lifecycle functions listed in modules.md. Input is a decoded JSON map with binary keys; output is a JSON-ready map.
