# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `app.ts` health handler |
| POST | /books | `201 Book` / `400` | `app.ts` create handler |
| GET | /books | `200 [Book]` (`?author=` substring, case-insensitive) | `app.ts` list handler |
| GET | /books/:id | `200 Book` / `404` | `app.ts` get-by-id handler |
| PUT | /books/:id | `200 Book` / `400` / `404` | `app.ts` update handler |
| DELETE | /books/:id | `204` / `404` | `app.ts` delete handler |
| (any) | * | `404 {error:"Not found"}` | fallback handler |

Error middleware maps malformed JSON bodies to `400 {error:"Invalid JSON body"}` and unexpected errors to `500`.

## Library API

`SqliteBookStore implements BookStore`: `create`, `list(authorFilter?)`, `getById(id)`, `update(id, patch)`, `delete(id)`, `close()`. `createApp(store)` returns an Express app, allowing tests to inject an in-memory store.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
