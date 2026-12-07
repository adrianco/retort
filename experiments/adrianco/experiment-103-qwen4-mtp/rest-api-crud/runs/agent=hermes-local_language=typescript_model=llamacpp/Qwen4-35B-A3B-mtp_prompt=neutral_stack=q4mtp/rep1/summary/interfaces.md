# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status:"ok"}` (200) | `app.ts` health handler |
| GET | /books | `[Book]` (200), honours `?author=` substring filter | `app.ts` list handler |
| POST | /books | `Book` (201 + `Location`), 400 on invalid input | `app.ts` create handler |
| GET | /books/:id | `Book` (200) / 404 / 400 non-numeric id | `app.ts` get handler |
| PUT | /books/:id | `Book` (200) / 404 / 400 | `app.ts` update handler |
| DELETE | /books/:id | 204 / 404 / 400 | `app.ts` delete handler |

Unmatched routes return a JSON 404; a central error handler returns JSON on all failures (malformed JSON → 400).

## Library API

- `createApp(store: BookStore): Express` — builds the app around an injected store.
- `BookStore` — `create`, `list(authorFilter?)`, `get`, `update`, `delete`, `close`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
