# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status} 200 \| 503` | `handler.clj:make-routes` (pings DB) |
| POST | /books | `Book 201 \| 400` | `handler.clj:make-routes` → `db/insert!` |
| GET | /books | `[Book] 200` (optional `?author=` exact filter) | `handler.clj:make-routes` → `db/find-all` |
| GET | /books/{id} | `Book 200 \| 404` | `handler.clj:make-routes` → `db/find-by-id` |
| PUT | /books/{id} | `Book 200 \| 400 \| 404` (full replace) | `handler.clj:make-routes` → `db/update!` |
| DELETE | /books/{id} | `"" 204 \| 404` | `handler.clj:make-routes` → `db/delete!` |

Errors return JSON `{"error": "..."}`; validation failures return `400 {"error":"validation failed","details":{field:msg}}`.

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT).

## Library API

`db/datasource`, `db/insert!`, `db/find-by-id`, `db/find-all`, `db/update!`, `db/delete!`, `db/ping`; `handler/app`; `validation/validate-book`; `core/start`.
