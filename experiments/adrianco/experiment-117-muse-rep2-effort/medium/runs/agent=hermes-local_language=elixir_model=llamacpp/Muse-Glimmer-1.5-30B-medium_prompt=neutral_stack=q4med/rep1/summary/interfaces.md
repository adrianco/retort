# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `router.ex:9` |
| POST | /books | `201 Book` / `400` validation / `400` bad JSON | `router.ex:13` |
| GET | /books | `200 [Book]`, optional `?author=` substring filter | `router.ex:27` |
| GET | /books/:id | `200 Book` / `404` | `router.ex:41` |
| PUT | /books/:id | `200 Book` / `404` / `400` validation | `router.ex:54` |
| DELETE | /books/:id | `204` / `404` | `router.ex:75` |
| (any) | _ | `404 {"error":"not found"}` | `router.ex:89` |

## Library API

`BooksAPI.Books`: `create/2`, `list/1`, `list_by_author/2`, `get/2`, `update/3`, `delete/2` — each takes an optional Repo server (enables isolated test DBs).

## Data schema

`books` table (SQLite via Exqlite): `id INTEGER PK AUTOINCREMENT`, `title TEXT NOT NULL`, `author TEXT NOT NULL`, `year INTEGER`, `isbn TEXT`. WAL journal mode.
