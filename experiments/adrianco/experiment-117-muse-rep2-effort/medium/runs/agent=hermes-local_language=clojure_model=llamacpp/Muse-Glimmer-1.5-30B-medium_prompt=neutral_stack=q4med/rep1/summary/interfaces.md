# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `handlers.clj:handle-health` |
| POST | /books | `201 Book` + `Location` header \| `400` | `handlers.clj:handle-create` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `handlers.clj:handle-list` |
| GET | /books/:id | `200 Book` \| `404` | `handlers.clj:handle-get` |
| PUT | /books/:id | `200 Book` \| `400` \| `404` | `handlers.clj:handle-update` |
| DELETE | /books/:id | `204` \| `404` | `handlers.clj:handle-delete` |
| * | (unmatched) | `404 {"error":"Not found"}` | `route/not-found` |

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT).

## Configuration

Environment variables: `PORT` (default `3000`), `BOOKS_DB` (default `books.db`).
