# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `app.c:handle_health` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `app.c:handle_get_books` |
| POST | /books | `201 Book` / `400` on missing title or author / invalid JSON | `app.c:handle_create_book` |
| GET | /books/{id} | `200 Book` / `404` / `400` on non-numeric id | `app.c:handle_get_book` |
| PUT | /books/{id} | `200 Book` / `404` / `400` on missing title/author | `app.c:handle_update_book` |
| DELETE | /books/{id} | `200 {message}` / `404` | `app.c:handle_delete_book` |

Unmatched method on a known path returns `405`; unknown path returns `404`.

## Data schema

`books` table (SQLite, `books.db`): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## CLI / library API

(none) — single server binary, no subcommands.
