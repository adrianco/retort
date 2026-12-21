# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `books_handler:route/4` |
| POST | /books | `201 Book` \| `400` | `books_handler:route/4` → `books_store:create/1` |
| GET | /books | `200 [Book]` (optional `?author=` substring, case-insensitive) | `books_handler:route/4` → `books_store:list_all/0` / `list_by_author/1` |
| GET | /books/{id} | `200 Book` \| `404` | `books_handler:route/4` → `books_store:get/1` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `books_handler:route/4` → `books_store:update/2` |
| DELETE | /books/{id} | `204` \| `404` | `books_handler:route/4` → `books_store:delete/1` |

Unknown path → `404`; known path with unsupported method → `405`; invalid JSON / missing fields → `400`; internal error → `500`. All non-204 bodies are JSON (`application/json`).

## Data schema

Mnesia `book` table (disc_copies, type set): `id` (pos_integer, key), `title` (binary), `author` (binary), `year` (integer | undefined), `isbn` (binary | undefined). `year`/`isbn` omitted from JSON when undefined.

## Library API

`books_store` gen_server: `create/1`, `get/1`, `list_all/0`, `list_by_author/1`, `update/2`, `delete/1`.
