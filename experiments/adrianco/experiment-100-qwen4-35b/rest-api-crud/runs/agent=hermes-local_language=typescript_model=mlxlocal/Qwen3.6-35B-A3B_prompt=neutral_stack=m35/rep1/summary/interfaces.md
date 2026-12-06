# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status:"ok"}` (200) | `app.ts` health handler |
| POST | /books | `Book` (201) / error (400, 409) | `app.ts` post handler |
| GET | /books | `[Book]` (200), optional `?author=` filter | `app.ts` list handler |
| GET | /books/:id | `Book` (200) / 400 / 404 | `app.ts` get-by-id handler |
| PUT | /books/:id | `Book` (200) / 400 / 404 / 409 | `app.ts` put handler |
| DELETE | /books/:id | `{message,book}` (200) / 400 / 404 | `app.ts` delete handler |
| * | (unmatched) | `{error:"Not found"}` (404) | fallback middleware |

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT UNIQUE, nullable).

## CLI commands

(none)

## Library API

`app` (Express application) exported from `src/app.ts`; `db` (better-sqlite3 handle) default-exported from `src/db.ts`.
