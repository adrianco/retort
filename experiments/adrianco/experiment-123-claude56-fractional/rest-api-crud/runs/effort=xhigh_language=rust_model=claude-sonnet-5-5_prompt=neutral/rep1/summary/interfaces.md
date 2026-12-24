# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` / `503 {"status":"unavailable"}` | `handlers.rs:health` |
| POST | /books | `201 Book` + `Location` header / `400` | `handlers.rs:create_book` |
| GET | /books[?author=] | `200 [Book]` / `400` | `handlers.rs:list_books` |
| GET | /books/{id} | `200 Book` / `404` / `400` | `handlers.rs:get_book` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `handlers.rs:update_book` |
| DELETE | /books/{id} | `204` / `404` / `400` | `handlers.rs:delete_book` |
| (fallback) | unknown route | `404 {"error":...}` | `handlers.rs:not_found` |
| (fallback) | known route, bad method | `405 {"error":...}` | `handlers.rs:method_not_allowed` |

Request bodies over `MAX_BODY_BYTES` (64 KiB) return `413`.

## Library API

`app(db: Db) -> Router` builds the router; `Db::open(path)` / `Db::open_in_memory()`
construct the persistence handle. Tests drive `app()` in-process via `tower::ServiceExt::oneshot`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
Index `idx_books_author` on `author COLLATE NOCASE`.
