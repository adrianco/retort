# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status:"ok"}` (200) | `app.ts` health handler |
| POST | /books | `Book` (201) \| `{error}` (400) | `app.ts` create handler → `store.create` |
| GET | /books | `[Book]` (200), optional `?author=` substring filter | `app.ts` list handler → `store.list` |
| GET | /books/:id | `Book` (200) \| `{error}` (404) | `app.ts` get handler → `store.get` |
| PUT | /books/:id | `Book` (200) \| `{error}` (400/404) | `app.ts` update handler → `store.update` |
| DELETE | /books/:id | `204 No Content` \| `{error}` (404) | `app.ts` delete handler → `store.delete` |
| * | (unmatched) | `{error:"Not found"}` (404) | fallback middleware |

Malformed JSON bodies are caught by an error middleware and returned as `{error:"Invalid JSON body"}` (400); unexpected errors return `{error:"Internal server error"}` (500).

## Library API

`BookStore(path)` — `create`, `list(author?)`, `get(id)`, `update(id, patch)`, `delete(id)`, `close()`. `createApp(store)` returns a configured `express.Express`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
