# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` 200 / 503 | `handlers.go:health` |
| POST | /books | `Book` 201 (+ `Location`) | `handlers.go:createBook` |
| GET | /books | `[Book]` 200 (`?author=` filter) | `handlers.go:listBooks` |
| GET | /books/{id} | `Book` 200 / 404 | `handlers.go:getBook` |
| PUT | /books/{id} | `Book` 200 / 404 | `handlers.go:updateBook` |
| DELETE | /books/{id} | 204 / 404 | `handlers.go:deleteBook` |

Unmatched method/path combinations return JSON 405 (with `Allow` header) or 404
via explicit fallback handlers registered in `NewHandler`.

## Data schema

`books` table (`store.go:schema`): id (INTEGER pk autoincrement), title (TEXT not
null), author (TEXT not null), year (INTEGER default 0), isbn (TEXT default '').
Index `idx_books_author` on author (COLLATE NOCASE) backs the author filter.

## Library API

`OpenStore(path)`, `(*Store).Create/List/Get/Update/Delete/Ping/Close`,
`NewHandler(store) http.Handler`.
