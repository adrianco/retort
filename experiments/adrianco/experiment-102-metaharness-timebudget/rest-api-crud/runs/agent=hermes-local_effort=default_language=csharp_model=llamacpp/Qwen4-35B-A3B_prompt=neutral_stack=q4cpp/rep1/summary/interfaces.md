# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status}` / `503` | `Program.cs:24` |
| POST | /books | `201 Book + Location` / `400 {error}` | `Program.cs:39` |
| GET | /books (`?author=`) | `200 [Book]` | `Program.cs:53` |
| GET | /books/{id:int} | `200 Book` / `404 {error}` | `Program.cs:60` |
| PUT | /books/{id:int} | `200 Book` / `400` / `404` | `Program.cs:68` |
| DELETE | /books/{id:int} | `204` / `404 {error}` | `Program.cs:84` |

## Library API

`IBookRepository`: `InitializeAsync`, `HealthCheckAsync`, `GetAllAsync(authorContains)`, `GetByIdAsync(id)`, `CreateAsync(input)`, `UpdateAsync(id, input)`, `DeleteAsync(id)`.

## Data schema

`Books` table (SQLite): `Id` (INTEGER PK AUTOINCREMENT), `Title` (TEXT NOT NULL), `Author` (TEXT NOT NULL), `Year` (INTEGER NULL), `Isbn` (TEXT NULL).

## CLI commands

(none)
