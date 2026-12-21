# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `server.c:handle_connection` |
| POST | /books | `201 Book` \| `400` \| `500` | `server.c:handle_create` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `server.c:handle_list` |
| GET | /books/{id} | `200 Book` \| `404` | `server.c:handle_get` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `server.c:handle_update` |
| DELETE | /books/{id} | `204` \| `404` | `server.c:handle_delete` |

Unmatched methods on a known path return `405`; unknown paths return `404`.

## Data schema

`books` table (SQLite, created on open in `db.c:db_open`):
`id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

- JSON: `jobj_parse` / `jobj_get` / `jobj_free`, `json_escape`, `url_decode` (json.h)
- Storage: `db_open`, `db_create`, `db_get`, `db_list`, `db_update`, `db_delete`, `book_to_json` (db.h)

## CLI

`book-api [PORT] [DB_PATH]`; also honors `PORT` and `DB_PATH` environment variables (defaults `8080`, `books.db`).
