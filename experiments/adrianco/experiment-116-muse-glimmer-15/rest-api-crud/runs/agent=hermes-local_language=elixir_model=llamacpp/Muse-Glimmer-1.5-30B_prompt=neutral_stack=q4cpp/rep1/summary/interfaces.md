# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` | `router.ex` get "/health" |
| POST | /books | 201 Book / 400 / 500 | `router.ex` post "/books" → `Books.create_book/1` |
| GET | /books | 200 `[Book]` (optional `?author=` substring filter) | `router.ex` get "/books" → `Books.list_books/1` |
| GET | /books/:id | 200 Book / 404 / 500 | `router.ex` get "/books/:id" → `Books.get_book/1` |
| PUT | /books/:id | 200 Book / 400 / 404 / 500 | `router.ex` put "/books/:id" → `Books.update_book/2` |
| DELETE | /books/:id | 204 (empty) / 404 / 500 | `router.ex` delete "/books/:id" → `Books.delete_book/1` |
| (any) | _ | 404 `{"error":"not found"}` | `router.ex` match _ |

Error bodies are JSON: `{"error": "<message>"}`.

## Data schema

`books` table (SQLite via Exqlite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL,
`author` TEXT NOT NULL, `year` INTEGER, `isbn` TEXT. Pragmas: WAL journal, foreign_keys ON.

## Library API (BooksApi.Books)

`list_books/1` (nil = all, binary = author LIKE filter), `get_book/1`, `create_book/1`,
`update_book/2` (title/author required, omitted year/isbn preserved), `delete_book/1`.
