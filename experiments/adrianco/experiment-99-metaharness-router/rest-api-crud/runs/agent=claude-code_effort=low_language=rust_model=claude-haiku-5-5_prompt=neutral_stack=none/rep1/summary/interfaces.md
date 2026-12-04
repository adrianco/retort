# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` / `503` | `lib.rs:health` |
| POST | /books | `201 Book` / `422` / `400` | `lib.rs:create_book` |
| GET | /books | `200 [Book]` (optional `?author=`) | `lib.rs:list_books` |
| GET | /books/{id} | `200 Book` / `404` / `400` | `lib.rs:get_book` |
| PUT | /books/{id} | `200 Book` / `404` / `422` / `400` | `lib.rs:update_book` |
| DELETE | /books/{id} | `204` / `404` / `400` | `lib.rs:delete_book` |

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

`app(Store) -> Router` builds the router; `Store` exposes CRUD + `ping`. `BookPayload::validate() -> Result<NewBook, ValidationErrors>` enforces required fields, year range (1–9999), and ISBN-10/13 checksum.
