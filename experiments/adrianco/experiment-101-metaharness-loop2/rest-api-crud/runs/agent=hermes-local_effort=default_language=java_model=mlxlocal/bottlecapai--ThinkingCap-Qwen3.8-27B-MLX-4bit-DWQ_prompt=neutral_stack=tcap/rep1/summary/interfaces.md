# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `HealthController.health` |
| POST | /books | `Book` (201 + Location) / 400 | `BookController.create` |
| GET | /books | `[Book]` (200), `?author=` filter | `BookController.list` |
| GET | /books/{id} | `Book` (200) / 400 / 404 | `BookController.get` |
| PUT | /books/{id} | `Book` (200) / 400 / 404 | `BookController.update` |
| DELETE | /books/{id} | 204 / 404 | `BookController.delete` |

## Data schema

`books` table: id (INTEGER pk autoincrement), title (TEXT not null), author (TEXT not null), year (INTEGER, nullable), isbn (TEXT, nullable).

## Error contract

JSON `{"error": "..."}` body on 400 (validation, unreadable JSON, bad path/param type) and 404 (book not found), produced by `GlobalExceptionHandler`.
