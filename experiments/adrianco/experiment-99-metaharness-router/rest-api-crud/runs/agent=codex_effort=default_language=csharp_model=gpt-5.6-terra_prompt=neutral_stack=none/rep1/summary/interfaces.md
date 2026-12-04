# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"healthy"}` | `Program.cs:16` |
| POST | /books | `201 Book` / `400 ValidationProblem` | `Program.cs:18` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `Program.cs:29` |
| GET | /books/{id:int} | `200 Book` / `404` | `Program.cs:38` |
| PUT | /books/{id:int} | `200 Book` / `400` / `404` | `Program.cs:44` |
| DELETE | /books/{id:int} | `204` / `404` | `Program.cs:60` |

## Data schema

`Books` table (SQLite via EF Core): Id (int, pk, identity), Title (str, required), Author (str, required, indexed), Year (int, nullable), Isbn (str, nullable).

## CLI commands

(none)

## Library API

(none — executable web host)
