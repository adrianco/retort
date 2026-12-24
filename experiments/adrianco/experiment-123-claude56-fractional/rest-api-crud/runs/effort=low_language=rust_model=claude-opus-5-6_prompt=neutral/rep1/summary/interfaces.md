# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` (pings DB) | `handlers.rs:health` |
| POST | /books | `201 Book` + `Location` header, `400` on invalid | `handlers.rs:create` |
| GET | /books | `200 [Book]`, optional `?author=` filter | `handlers.rs:list` |
| GET | /books/{id} | `200 Book \| 404` | `handlers.rs:get` |
| PUT | /books/{id} | `200 Book \| 404`, `400` on invalid | `handlers.rs:update` |
| DELETE | /books/{id} | `204 \| 404` | `handlers.rs:delete` |
| (fallback) | any | `404 {"error":...}` | `handlers.rs:not_found` |
| (405 fallback) | known path, wrong method | `405 {"error":...}` | `handlers.rs:method_not_allowed` |

Errors render as `{"error": "message"}`. Missing `Content-Type: application/json`
yields `415` (axum `JsonRejection`); a non-integer id yields `400`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
Index `idx_books_author` on `author COLLATE NOCASE` backs the case-insensitive filter.

## Library API

`books_api::app(Db) -> Router`; `Db::open`, `Db::open_in_memory`, and the CRUD
methods on `Db`. Validated input flows `BookInput` → `NewBook` via `validate()`.
