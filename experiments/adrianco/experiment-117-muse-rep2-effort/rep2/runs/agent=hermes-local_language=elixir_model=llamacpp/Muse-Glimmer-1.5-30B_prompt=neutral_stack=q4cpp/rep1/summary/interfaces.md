# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `router.ex` |
| POST | /books | `201 Book` / `400` / `500` | `router.ex` → `Books.create/1` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `router.ex` → `Books.list/1` |
| GET | /books/:id | `200 Book` / `404` | `router.ex` → `Books.get/1` |
| PUT | /books/:id | `200 Book` / `400` / `404` | `router.ex` → `Books.update/2` |
| DELETE | /books/:id | `204` (empty) / `404` | `router.ex` → `Books.delete/1` |
| (any) | /* | `404 {"error":"Not found"}` | `match _` fallback |

All responses are `application/json` (except the 204 empty body). Errors are `{"error": "<message>"}`.

## Data schema

`books` table (SQLite via Exqlite):
- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `title` TEXT NOT NULL
- `author` TEXT NOT NULL
- `year` INTEGER (nullable)
- `isbn` TEXT (nullable)

## Library API

`BooksApi.Books`: `create/1`, `list/0,1`, `get/1`, `update/2`, `delete/1` — returns `{:ok, ...}` / `{:error, :not_found}` / `{:error, {:validation, msg}}` / `{:error, :db}`.
