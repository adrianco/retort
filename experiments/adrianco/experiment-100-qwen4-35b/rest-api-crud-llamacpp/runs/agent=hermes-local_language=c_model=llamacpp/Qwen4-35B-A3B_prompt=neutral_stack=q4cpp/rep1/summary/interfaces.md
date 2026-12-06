# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` | `app.c:handle_health` |
| POST | /books | 201 book \| 400 | `app.c:handle_create` |
| GET | /books | 200 `[book]` (`?author=` filter) | `app.c:handle_list` |
| GET | /books/{id} | 200 book \| 404 | `app.c:handle_get` |
| PUT | /books/{id} | 200 book \| 400 \| 404 | `app.c:handle_update` |
| DELETE | /books/{id} | 204 \| 404 | `app.c:handle_delete` |

Known paths with an unsupported method return 405; unknown paths return 404.
All JSON responses use `Content-Type: application/json; charset=utf-8`.

## Data schema

`books` table (`db.c:SCHEMA`): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL,
`author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).
All statements are parameterized (`sqlite3_bind_*`).

## CLI

`./book-api [--port N] [--db PATH]` (`main.c`) — defaults to an ephemeral/port default
and `books.db`.

## Library API

- JSON: `json_parse`, `json_free`, `json_object_get`, `json_builder_new/finish`, `jb_*`
- DB: `db_open/close/add/get/list/update/delete`, `db_book_free`, `db_book_array_free`
- App: `app_new`, `app_free`, `app_handle`, `app_response_free`
- HTTP: `http_server_start`, `http_server_stop`
