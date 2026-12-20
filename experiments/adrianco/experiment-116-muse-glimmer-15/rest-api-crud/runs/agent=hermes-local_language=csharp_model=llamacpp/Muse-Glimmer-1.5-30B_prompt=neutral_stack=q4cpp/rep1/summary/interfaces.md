# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:ok}` \| `503 {status:unhealthy}` | `Program.cs:25` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `Program.cs:30` |
| GET | /books/{id:int} | `200 Book` \| `404` | `Program.cs:32` |
| POST | /books | `201 Book` + `Location` \| `400 {error}` | `Program.cs:38` |
| PUT | /books/{id:int} | `200 Book` \| `400 {error}` \| `404` | `Program.cs:46` |
| DELETE | /books/{id:int} | `204` \| `404` | `Program.cs:54` |

## Library API

`BookRepository` (BookApi/Data/BookRepository.cs): `Ping()`, `GetAll(string? author)`, `GetById(int)`, `Create(BookInput)`, `Update(int, BookInput)`, `Delete(int)`.

## Data schema

`books` table (SQLite): `Id` (INTEGER PK AUTOINCREMENT), `Title` (TEXT NOT NULL), `Author` (TEXT NOT NULL), `Year` (INTEGER NULL), `Isbn` (TEXT NULL).
