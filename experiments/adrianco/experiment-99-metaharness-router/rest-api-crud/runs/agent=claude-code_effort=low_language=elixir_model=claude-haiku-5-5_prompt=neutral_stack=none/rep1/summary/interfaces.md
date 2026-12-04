# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status}` / `503` | `router.ex:15` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `router.ex:22` |
| POST | /books | `201 Book` + `Location` / `422 {errors}` / `400` | `router.ex:34` |
| GET | /books/:id | `200 Book` / `404` | `router.ex:50` |
| PUT | /books/:id | `200 Book` / `422 {errors}` / `400` / `404` | `router.ex:59` |
| DELETE | /books/:id | `204` / `404` | `router.ex:79` |
| (any) | * | `404 {error}` | `router.ex:88` |

Status codes used: 200, 201, 204, 400 (malformed JSON), 404 (unknown route/book or non-numeric id), 422 (validation), 503 (DB unavailable).

## Library API

- `BookApi.Store` — GenServer: `create/2`, `list/2`, `get/2`, `update/3`, `delete/2`, `clear/1`, `ping/1`.
- `BookApi.Book` — pure validation: `build/1`, `apply_params/2`, `empty/0`.

## Data schema

`books` table (SQLite via `exqlite`):
`id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT).
