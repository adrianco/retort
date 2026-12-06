# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"healthy"}` / `503 {status:"unhealthy"}` | `Program.cs` MapGet |
| POST | /books | `201 Book` + Location / `400 {errors}` | `Program.cs` MapPost |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `Program.cs` MapGet |
| GET | /books/{id:long} | `200 Book` / `404 {error}` | `Program.cs` MapGet |
| PUT | /books/{id:long} | `200 Book` / `400 {errors}` / `404 {error}` | `Program.cs` MapPut |
| DELETE | /books/{id:long} | `204` / `404 {error}` | `Program.cs` MapDelete |

## Data schema

`Books` table (SQLite, auto-created on startup):
Id (INTEGER PK AUTOINCREMENT), Title (TEXT NOT NULL), Author (TEXT NOT NULL), Year (INTEGER NULL), Isbn (TEXT NULL).

## Library API

`BookRepository` — Initialize, GetAll(authorFilter), GetById(id), Create(book), Update(id, book), Delete(id), DeleteAll, Ping. A new connection is opened per operation. Author filter uses `LIKE` with escaped wildcards for literal case-insensitive substring matching.
