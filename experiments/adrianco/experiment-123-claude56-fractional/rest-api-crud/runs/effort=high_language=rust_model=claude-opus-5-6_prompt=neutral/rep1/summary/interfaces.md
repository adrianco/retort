# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` or `503 {"status":"unavailable"}` | `api.rs:health` |
| GET | /books | `200 [Book]`, optional `?author=` filter | `api.rs:list_books` |
| POST | /books | `201 Book` + `Location` header, `400` on validation | `api.rs:create_book` |
| GET | /books/{id} | `200 Book` \| `400` (bad id) \| `404` | `api.rs:get_book` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `api.rs:update_book` |
| DELETE | /books/{id} | `204` \| `400` \| `404` | `api.rs:delete_book` |

Unknown paths return `404` and wrong methods return `405`, both as JSON `{"error":...}`.

## Library API (crate `books_api`)

`router(store: Store) -> Router`, `Store::{open,in_memory,create,list,get,update,delete,ping}`,
`BookInput::validate() -> Result<NewBook, FieldErrors>`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL COLLATE NOCASE), `year` (INTEGER nullable), `isbn` (TEXT nullable).
Index `books_author` on `author`.
