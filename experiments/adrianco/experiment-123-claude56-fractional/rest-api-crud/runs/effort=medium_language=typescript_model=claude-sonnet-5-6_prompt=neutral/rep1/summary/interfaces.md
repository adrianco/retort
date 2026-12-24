# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `app.ts:/health` (calls `store.ping()`) |
| POST | /books | `201 Book` + `Location` / `400` | `app.ts:/books` → `validateBook`, `store.create` |
| GET | /books | `200 [Book]` / `400` (repeated `?author=`) | `app.ts:/books` → `store.list(author)` |
| GET | /books/:id | `200 Book` / `404` | `app.ts:/books/:id` → `store.get` |
| PUT | /books/:id | `200 Book` / `400` / `404` | `app.ts:/books/:id` → `validateBook`, `store.update` |
| DELETE | /books/:id | `204` / `404` | `app.ts:/books/:id` → `store.delete` |
| * | (any other) | `404 {error:"not found"}` | fallthrough handler |

Malformed JSON bodies are caught by an Express error handler and mapped to their 4xx status.

## Data schema

`books` table (SQLite via `node:sqlite` `DatabaseSync`):
`id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL),
`year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

- `createStore(path)` → `Store` with `get/list/create/update/delete/ping/close`.
- `createApp(store)` → Express application.
- `validateBook(body)` → tagged-union `ValidationResult`.
