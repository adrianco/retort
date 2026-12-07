# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:ok}` | `handlers.clj:health` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `handlers.clj:list-books` |
| POST | /books | `201 Book` + `Location` header / `400` | `handlers.clj:create-book` |
| GET | /books/:id | `200 Book` / `404` / `400` (bad id) | `handlers.clj:get-book` |
| PUT | /books/:id | `200 Book` / `404` / `400` | `handlers.clj:update-book` |
| DELETE | /books/:id | `204` / `404` / `400` | `handlers.clj:delete-book` |
| ANY | /* | `404 {error}` | `handlers.clj:not-found` |

## Data schema

`books` table (SQLite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL,
`author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).

## Configuration

Env vars: `PORT` (default 3000), `BOOKS_DB` (default `books.db`).
