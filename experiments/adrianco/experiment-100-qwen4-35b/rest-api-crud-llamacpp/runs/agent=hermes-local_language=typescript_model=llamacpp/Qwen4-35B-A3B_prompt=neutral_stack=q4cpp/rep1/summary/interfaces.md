# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `app.ts` inline |
| POST | /books | `201 Book \| 400` | `routes/books.ts` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `routes/books.ts` |
| GET | /books/:id | `200 Book \| 400 \| 404` | `routes/books.ts` |
| PUT | /books/:id | `200 Book \| 400 \| 404` | `routes/books.ts` |
| DELETE | /books/:id | `204 \| 400 \| 404` | `routes/books.ts` |
| (any) | /* (unmatched) | `404 {error}` | `app.ts` fallback |

## Data schema

`books` table (SQLite via better-sqlite3): id (INTEGER PK AUTOINCREMENT), title (TEXT NOT NULL), author (TEXT NOT NULL), year (INTEGER, nullable), isbn (TEXT, nullable), created_at (TEXT), updated_at (TEXT).

## Library API

Repository functions (`src/repository.ts`): `createBook`, `getAllBooks(authorFilter?)`, `getBookById`, `updateBook`, `deleteBook` — each accepts an optional injectable `Database` for testing.

## CLI commands

(none)
