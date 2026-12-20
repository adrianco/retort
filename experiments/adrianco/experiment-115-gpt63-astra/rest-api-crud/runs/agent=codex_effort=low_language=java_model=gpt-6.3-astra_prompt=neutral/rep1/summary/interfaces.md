# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` 200 | `Books.java:health` |
| GET | /books | `[Book]` 200 (optional `?author=` filter) | `Books.java:list` |
| GET | /books/{id} | `Book` 200 / 404 | `Books.java:get` |
| POST | /books | `Book` 201 + Location / 400 | `Books.java:create` |
| PUT | /books/{id} | `Book` 200 / 404 / 400 | `Books.java:replace` |
| DELETE | /books/{id} | 204 / 404 | `Books.java:delete` |

## Error handling

- `Missing` (RuntimeException) → `@ExceptionHandler` returns 404 `{error}` JSON.
- `MethodArgumentNotValidException` → `@ExceptionHandler` returns 400 `{error}` JSON.

## Data schema

`books` table (H2): `id` (BIGINT identity, pk), `title` (VARCHAR NOT NULL), `author` (VARCHAR NOT NULL), `published` (INT, aliased to `year` in JSON), `isbn` (VARCHAR).

## Request body

`Input` record: `title` (@NotBlank), `author` (@NotBlank), `year` (Integer), `isbn` (String).
