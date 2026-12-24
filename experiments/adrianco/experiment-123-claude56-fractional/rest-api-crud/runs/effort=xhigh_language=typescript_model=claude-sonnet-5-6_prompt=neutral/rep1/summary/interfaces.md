# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status:"ok"}` 200 / `{status:"unavailable"}` 503 | `app.ts` health handler (calls `books.ping()`) |
| POST | /books | `Book` 201 (+ `Location`) / 400 / 413 / 415 | `app.ts` create handler |
| GET | /books | `[Book]` 200 (optional `?author=` filter) / 400 on repeated filter | `app.ts` list handler |
| GET | /books/:id | `Book` 200 / 404 / 400 (bad id) | `app.ts` get-by-id handler |
| PUT | /books/:id | `Book` 200 / 400 / 404 / 415 | `app.ts` update handler |
| DELETE | /books/:id | 204 / 404 / 400 (bad id) | `app.ts` delete handler |
| * | (any other) | `{error:"Not found"}` 404 | fallthrough handler |

## Library API

- `createApp(books: BookRepository): Express` — builds the configured app.
- `BookRepository(path)` with `create / list(author?) / get(id) / update(id,input) / delete(id) / ping / close`.
- `validateBook(body): ValidationResult` — discriminated-union result (`ok` true/false).

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `author_key` (TEXT NOT NULL, indexed, NFC-lowercased for case/diacritic-insensitive filtering), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
