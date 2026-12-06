# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `app.ts` health handler |
| POST | /books | `201 Book` (+ `Location`) \| `400` | `app.ts` create handler |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `app.ts` list handler |
| GET | /books/:id | `200 Book` \| `400` \| `404` | `app.ts` get handler |
| PUT | /books/:id | `200 Book` \| `400` \| `404` | `app.ts` update handler |
| DELETE | /books/:id | `204` \| `400` \| `404` | `app.ts` delete handler |
| (any) | * | `404 {error:"not found"}` | fallthrough middleware |

Malformed JSON bodies are caught by the error middleware and returned as `400 {error:"invalid JSON in request body"}`.

## Library API (BookStore, src/db.ts)

`create(NewBook) → Book`, `list(authorFilter?) → Book[]`, `get(id) → Book | undefined`, `update(id, BookUpdate) → Book | undefined`, `remove(id) → boolean`, `count() → number`, `close()`.

## Data schema

`books` table: `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable). Stored via Node's built-in `node:sqlite` (zero native deps).
