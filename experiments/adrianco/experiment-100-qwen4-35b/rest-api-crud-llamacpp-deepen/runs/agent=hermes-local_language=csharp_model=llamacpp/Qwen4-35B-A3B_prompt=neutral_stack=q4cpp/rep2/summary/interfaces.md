# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:healthy}` / `503 {status:unhealthy}` | `Program.cs` (MapGet /health) |
| POST | /books | `201 Book` + Location / `400 {error}` | `Program.cs` (MapPost /books) |
| GET | /books | `200 [Book]` (optional `?author=` substring, case-insensitive) | `Program.cs` (MapGet /books) |
| GET | /books/{id:int} | `200 Book` / `404 {error}` | `Program.cs` (MapGet /books/{id}) |
| PUT | /books/{id:int} | `200 Book` / `400 {error}` / `404 {error}` | `Program.cs` (MapPut /books/{id}) |
| DELETE | /books/{id:int} | `204` / `404 {error}` | `Program.cs` (MapDelete /books/{id}) |

## Library API

`IBookRepository`: `Create`, `GetAll(authorFilter)`, `GetById`, `Update`, `Delete`, `Ping`.

## Data schema

`Books` table: `Id` (INTEGER PK AUTOINCREMENT), `Title` (TEXT NOT NULL), `Author` (TEXT NOT NULL), `Year` (INTEGER NULL), `Isbn` (TEXT NULL).
