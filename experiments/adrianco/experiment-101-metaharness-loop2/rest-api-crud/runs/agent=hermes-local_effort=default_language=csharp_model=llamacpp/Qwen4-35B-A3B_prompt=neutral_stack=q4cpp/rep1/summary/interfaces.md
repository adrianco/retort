# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:healthy}` / `503 {status:unhealthy}` | `Program.cs:33` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `Program.cs:46` |
| GET | /books/{id:int} | `200 Book` / `404 {error}` | `Program.cs:52` |
| POST | /books | `201 Book` + `Location` / `400 {error}` | `Program.cs:60` |
| PUT | /books/{id:int} | `200 Book` / `400 {error}` / `404 {error}` | `Program.cs:72` |
| DELETE | /books/{id:int} | `204` / `404 {error}` | `Program.cs:86` |

Non-numeric ids (e.g. `/books/abc`) fail the `{id:int}` route constraint and fall through to `404`.

## Data schema

`Books` table (`BookRepository.cs:52`): `Id` INTEGER PK AUTOINCREMENT, `Title` TEXT NOT NULL, `Author` TEXT NOT NULL, `Year` INTEGER NULL, `Isbn` TEXT NULL.

## Library API

`IBookRepository` (`BookRepository.cs:11`): `InitializeAsync`, `InsertAsync`, `GetAllAsync(authorFilter)`, `GetByIdAsync`, `UpdateAsync`, `DeleteAsync`, `HealthCheckAsync`.
