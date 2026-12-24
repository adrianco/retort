# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` 200 / 503 | `app.ts` health handler (calls `store.ping()`) |
| POST | /books | `Book` 201 (+ `Location`) / 400 | `app.ts` → `store.create` |
| GET | /books | `[Book]` 200 / 400 | `app.ts` → `store.list(author?)` |
| GET | /books/{id} | `Book` 200 / 400 / 404 | `app.ts` → `store.get` |
| PUT | /books/{id} | `Book` 200 / 400 / 404 | `app.ts` → `store.update` |
| DELETE | /books/{id} | empty 204 / 400 / 404 | `app.ts` → `store.delete` |

Unknown routes return `404 {error}`; malformed JSON returns `400`.

## Library API

- `BookStore(path)` — `create/list/get/update/delete/ping/close`.
- `validateBook(body) -> ValidationResult` — discriminated union `{ok:true,value}` | `{ok:false,details}`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL),
`year` (INTEGER, nullable), `isbn` (TEXT, nullable). Case-insensitive index on `author`.
