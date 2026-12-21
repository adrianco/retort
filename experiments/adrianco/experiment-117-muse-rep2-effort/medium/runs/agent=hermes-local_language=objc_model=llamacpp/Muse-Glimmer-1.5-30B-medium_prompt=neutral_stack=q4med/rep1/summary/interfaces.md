# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status: ok}` | `BookAPI.m:handleMethod` |
| POST | /books | `201 Book` \| `400` | `BookAPI.m:handleMethod` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `BookAPI.m:handleMethod` |
| GET | /books/{id} | `200 Book` \| `404` | `BookAPI.m:handleMethod` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `BookAPI.m:handleMethod` |
| DELETE | /books/{id} | `204` \| `404` | `BookAPI.m:handleMethod` |

Unsupported methods on a known path return `405`; unknown paths return `404`. All error bodies are `{"error": "..."}`.

## Library API (socket-free, unit-testable)

`BookAPI -handleMethod:path:queryString:body:` → `NSDictionary{status: NSNumber, jsonObject: id|NSNull}`.
`BookStore` exposes CRUD + filtered list over SQLite.

## Data schema

`books` table (SQLite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).
