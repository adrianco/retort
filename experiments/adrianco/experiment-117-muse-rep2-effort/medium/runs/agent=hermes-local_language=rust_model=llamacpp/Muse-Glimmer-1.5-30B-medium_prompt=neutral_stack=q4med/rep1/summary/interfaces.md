# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `lib.rs:health` |
| POST | /books | `Book` (201) / `{"error"}` (400) | `lib.rs:create_book` |
| GET | /books | `[Book]` (200), optional `?author=` filter | `lib.rs:list_books` |
| GET | /books/{id} | `Book` (200) / `{"error"}` (404) | `lib.rs:get_book` |
| PUT | /books/{id} | `Book` (200) / 400 / 404 | `lib.rs:update_book` |
| DELETE | /books/{id} | 204 / `{"error"}` (404) | `lib.rs:delete_book` |

## Library API

- `create_app(db_path: &str) -> Router` — builds the fully-wired Axum router with shared SQLite state.
- `init_db(conn: &Connection)` — creates the `books` table if absent.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
