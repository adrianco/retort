# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookController.java:health` |
| POST | /books | `201 Book` / `400 {"error"}` | `BookController.java:create` |
| GET | /books | `200 [Book]` (`?author=` filter) | `BookController.java:list` |
| GET | /books/{id} | `200 Book` / `404` | `BookController.java:get` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `BookController.java:update` |
| DELETE | /books/{id} | `204` / `404` | `BookController.java:delete` |

## Data schema

`books` table (schema.sql): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
Stored in embedded SQLite (`jdbc:sqlite:books.db`).

## Library API

`BookRepository`: `create(BookRequest)`, `findAll()`, `findByAuthor(String)`,
`findById(Long)`, `update(Long, BookRequest)`, `deleteById(Long)`.

## CLI commands

(none)
