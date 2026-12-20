# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `main.c:route` (inline) |
| POST | /books | `201 Book` / `400 {error}` | `main.c:handle_create` |
| GET | /books | `200 [Book]`; `?author=` exact case-insensitive filter | `main.c:handle_list` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `main.c:handle_get` |
| PUT | /books/{id} | `200 Book` / `404` / `400` (full replace; title+author required) | `main.c:handle_update` |
| DELETE | /books/{id} | `204` / `404 {error}` | `main.c:handle_delete` |

Unknown paths → `404`; wrong method on a known path → `405`; malformed request/JSON → `400`.

## Data schema

`books` table (SQLite, auto-created in `db.c:db_open`):
`id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API (db.h)

`db_open/db_close`, `db_create`, `db_get`, `db_list` (optional author filter), `db_update`, `db_delete`, `book_free`. All queries parameterized via `sqlite3_bind_*`.

## Configuration

Environment: `PORT` (default 8080), `DB_PATH` (default `books.db`).
