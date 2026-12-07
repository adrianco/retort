# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `server.cpp:handle_request` |
| POST | /books | `201 Book` + `Location` header, or `400` | `server.cpp:handle_create` |
| GET | /books | `200 [Book]` (optional `?author=` exact filter) | `server.cpp:handle_list` |
| GET | /books/{id} | `200 Book` \| `404` \| `400` (bad id) | `server.cpp:handle_get_one` |
| PUT | /books/{id} | `200 Book` (partial merge) \| `404` \| `400` | `server.cpp:handle_update` |
| DELETE | /books/{id} | `204` \| `404` | `server.cpp:handle_delete_one` |

Unknown paths return `404`; unsupported methods on a known path return `405` with an `Allow` header. All non-204 responses carry `Content-Type: application/json`.

## Data schema

`books` table (SQLite):

| Column | Type | Notes |
|--------|------|-------|
| id | INTEGER | PRIMARY KEY AUTOINCREMENT |
| title | TEXT | NOT NULL |
| author | TEXT | NOT NULL |
| year | INTEGER | nullable |
| isbn | TEXT | nullable |

## Library API

- `bookapi::BookStore` — `create`, `get`, `list(author_filter)`, `update`, `remove` (mutex-serialized, prepared statements).
- `bookapi::BookServer` — `start(port)`, `port()`, `stop()`, `wait()` (Beast/Asio hidden behind pimpl).
- `bookapi::json::Value` — `parse`, `dump`, typed factories and accessors.

## CLI

`bookapi_server [port] [db_path]` — port defaults to `$PORT` or 8080; db to `$DB_PATH` or `books.db`.
