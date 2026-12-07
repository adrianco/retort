# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `book_api.c` (inline, dispatch) |
| GET | /books | `200 {"count":n,"books":[...]}` (optional `?author=` exact, case-insensitive filter) | `book_api.c:handle_list` |
| POST | /books | `201 {"book":{...}}` + `Location: /books/{id}` \| `400` | `book_api.c:handle_create` |
| GET | /books/{id} | `200 {"book":{...}}` \| `404` | `book_api.c:handle_get` |
| PUT | /books/{id} | `200 {"book":{...}}` (full replace) \| `400` \| `404` | `book_api.c:handle_update` |
| DELETE | /books/{id} | `204` \| `404` | `book_api.c:handle_delete` |

Wrong method on a known path returns `405` with an `Allow` header. Unknown paths and non-numeric/non-positive ids return `404`. Malformed JSON or missing/blank `title`/`author` returns `400`.

## Data schema

`books` table (SQLite):
- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `title` TEXT NOT NULL
- `author` TEXT NOT NULL
- `year` INTEGER (nullable)
- `isbn` TEXT (nullable)

## Library API (exported C symbols)

- `book_api_dispatch(db, req, res)` — route + handle one request
- `book_api_validate(...)` — field validation (title/author required non-blank, year int, isbn string)
- `store_*` — CRUD over SQLite
- `json_parse` / `json_object_get` / `json_append_string` — JSON codec
- `http_server_start` / `http_server_stop` — server lifecycle

## CLI

`./bookapi [--host ADDR] [--port PORT] [--db PATH]`
