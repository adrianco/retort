# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:healthy}` / `503 {status:unhealthy}` | `Program.cs` MapGet /health |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `Program.cs` MapGet /books |
| GET | /books/{id:int} | `200 Book` / `404 {error}` | `Program.cs` MapGet /books/{id} |
| POST | /books | `201 Book` + `Location` / `400 {error}` | `Program.cs` MapPost /books |
| PUT | /books/{id:int} | `200 Book` / `400 {error}` / `404 {error}` | `Program.cs` MapPut /books/{id} |
| DELETE | /books/{id:int} | `204` / `404 {error}` | `Program.cs` MapDelete /books/{id} |

## Data schema

`Books` table (SQLite): `Id` (INTEGER pk autoincrement), `Title` (TEXT not null),
`Author` (TEXT not null), `Year` (INTEGER null), `Isbn` (TEXT null).

## Library API

`IBookRepository`: `Initialize()`, `Create(BookInput)`, `GetAll(string? authorFilter)`,
`GetById(int)`, `Update(int, BookInput)`, `Delete(int)`, `Ping()`.

Records: `Book(int Id, string Title, string Author, int? Year, string? Isbn)`,
`BookInput(string? Title, string? Author, int? Year, string? Isbn)`.
