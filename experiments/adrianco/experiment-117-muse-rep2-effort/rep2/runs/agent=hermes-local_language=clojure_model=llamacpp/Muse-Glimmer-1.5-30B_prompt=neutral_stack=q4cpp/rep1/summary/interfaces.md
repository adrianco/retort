# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `handlers.clj:make-handlers :health` |
| POST | /books | `201 Book` + Location header, or `400` | `handlers.clj:make-handlers :create` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `handlers.clj:make-handlers :list` |
| GET | /books/:id | `200 Book` / `404` / `400` (non-integer id) | `handlers.clj:make-handlers :get-one` |
| PUT | /books/:id | `200 Book` / `404` / `400` | `handlers.clj:make-handlers :update` |
| DELETE | /books/:id | `204` / `404` / `400` | `handlers.clj:make-handlers :delete` |
| ANY | * | `404 {"error":"not found"}` | fallback route |

## Data schema

`books` table (SQLite): id (INTEGER PK AUTOINCREMENT), title (TEXT NOT NULL), author (TEXT NOT NULL), year (INTEGER), isbn (TEXT).

## CLI commands

(none)

## Library API

(none exported beyond `handlers/app` used to build the Ring handler)
