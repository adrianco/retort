# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status, database}` (503 if DB down) | `app.cpp` /health lambda |
| POST | /books | `201 Book` + `Location` header (400 on validation) | `app.cpp` Post /books |
| GET | /books | `200 [Book]`, `?author=` exact filter | `app.cpp` Get /books |
| GET | /books/{id} | `200 Book` / `404` / `400` bad id | `app.cpp` Get /books/{id} |
| PUT | /books/{id} | `200 Book` (full replace) / `404` / `400` | `app.cpp` Put /books/{id} |
| DELETE | /books/{id} | `204` / `404` / `400` bad id | `app.cpp` Delete /books/{id} |

Errors return JSON `{"error": "..."}`; validation failures add `"details": [...]`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Index `idx_books_author` on `author`.

## Library API

`BookRepository`: `create`, `find`, `list(author?)`, `update`, `remove`, `ping` (all mutex-guarded). `parse_book(json)` → `Book` (throws `ValidationError`), `book_to_json(Book)` → json.
