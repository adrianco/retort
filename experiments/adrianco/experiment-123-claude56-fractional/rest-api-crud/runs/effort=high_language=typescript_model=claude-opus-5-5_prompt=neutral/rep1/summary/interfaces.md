# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status,database,uptime}` / `503` | `app.ts:/health` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `app.ts:/books` |
| POST | /books | `201 Book` + `Location` / `400` / `409` | `app.ts:/books` |
| GET | /books/:id | `200 Book` / `400` / `404` | `app.ts:/books/:id` |
| PUT | /books/:id | `200 Book` / `400` / `404` / `409` | `app.ts:/books/:id` |
| DELETE | /books/:id | `204` / `400` / `404` | `app.ts:/books/:id` |
| (any) | /* | `404 {error:"Not found"}` | catch-all |

## Library API

- `createApp(repo: BookRepository): express.Express` — app factory (repo injected for testing)
- `BookRepository` — `list({author?})`, `get(id)`, `create(input)`, `update(id,input)`, `delete(id)`, `ping()`, `close()`
- `validateBookInput(body)`, `normalizeIsbn(raw)`, `parseId(raw)`

## Data schema

`books` table (SQLite via `node:sqlite`): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL,
`author` TEXT NOT NULL, `year` INTEGER NULL, `isbn` TEXT UNIQUE NULL, `created_at` TEXT NOT NULL,
`updated_at` TEXT NOT NULL. Index `idx_books_author` on `author COLLATE NOCASE`.
