# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status} \| 503` | `handlers.go:health` |
| POST | /books | `Book` (201) + `Location` header | `handlers.go:createBook` |
| GET | /books | `[Book]` (200), `?author=` filter | `handlers.go:listBooks` |
| GET | /books/{id} | `Book \| 404` | `handlers.go:getBook` |
| PUT | /books/{id} | `Book \| 404` | `handlers.go:updateBook` |
| DELETE | /books/{id} | `204 \| 404` | `handlers.go:deleteBook` |

Routing uses Go 1.22+ `net/http.ServeMux` method+path patterns (`"GET /books/{id}"`), so unmatched methods yield 405 automatically.

## Data schema

`books` table: id (INTEGER pk autoincrement), title (TEXT not null), author (TEXT not null), year (INTEGER default 0), isbn (TEXT default '').

## Library API

Exported: `NewServer(*Store) *Server`, `NewStore(path) (*Store, error)`, `Store.{Create,List,Get,Update,Delete,Ping,Close}`, `Book`, `ErrNotFound`.
