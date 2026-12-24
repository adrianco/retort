# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{status:"ok"}` / 503 `{status:"unavailable"}` | `app.ts` health handler |
| POST | /books | 201 `Book` + `Location` / 400 / 415 | `app.ts` create handler |
| GET | /books | 200 `[Book]` (optional `?author=` substring, case-insensitive) / 400 | `app.ts` list handler |
| GET | /books/:id | 200 `Book` / 400 / 404 | `app.ts` get handler |
| PUT | /books/:id | 200 `Book` / 400 / 404 / 415 | `app.ts` update handler |
| DELETE | /books/:id | 204 empty / 400 / 404 | `app.ts` delete handler |
| * | (any other) | 404 JSON | fall-through handler |

## Library API

- `createApp(books: BookRepository): Express`
- `BookRepository(path)` — `create`, `list(author?)`, `get(id)`, `update(id, input)`, `delete(id)`, `ping()`, `close()`
- `validateBook(body): ValidationResult`, `parseId(raw): number | undefined`

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). A custom deterministic `fold()` SQL function normalizes NFC + lowercase for Unicode-aware author filtering.
