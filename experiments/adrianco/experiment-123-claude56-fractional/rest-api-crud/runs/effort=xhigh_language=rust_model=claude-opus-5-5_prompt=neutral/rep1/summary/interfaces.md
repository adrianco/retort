# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status, database}` \| `503` | `handlers.rs:health` |
| GET | /books | `200 [Book]` | `handlers.rs:list_books` |
| GET | /books?author= | `200 [Book]` (case-insensitive substring filter) | `handlers.rs:list_books` |
| POST | /books | `201 Book` + `Location` \| `400` | `handlers.rs:create_book` |
| GET | /books/{id} | `200 Book` \| `400` \| `404` | `handlers.rs:get_book` |
| PUT/PATCH | /books/{id} | `200 Book` \| `400` \| `404` | `handlers.rs:update_book` |
| DELETE | /books/{id} | `204` \| `404` | `handlers.rs:delete_book` |
| (any) unknown path | `404 {error}` | `handlers.rs:not_found` |
| (bad method) known path | `405 {error}` | `handlers.rs:method_not_allowed` |

## Library API

`app(db: Db) -> Router` builds the full router; `Db::open(path)` / `Db::open_in_memory()`
construct storage. Exposed so tests drive the router in-process without a socket.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable),
`created_at` (TEXT), `updated_at` (TEXT). Index `idx_books_author` on `author`.
WAL journal mode; 5s busy timeout.

## Error body format

`{"error": "<message>"}`; validation errors add `{"details": [{field, message}, ...]}`.
