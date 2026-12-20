# Book API

ASP.NET Core (.NET 11) REST API for managing a book collection, backed by SQLite
(`Microsoft.Data.Sqlite`, file `books.db` by default).

## Setup

Requires the .NET 11 SDK.

    dotnet restore

## Run

    dotnet run --project BookApi

Defaults to http://localhost:5242 (see `BookApi/Properties/launchSettings.json`).
Change the database file with `BookApi:DatabasePath` in `appsettings.json` or
`BookApi__DatabasePath` environment variable.

## Test

    dotnet test

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` (200) or 503 if DB unreachable |
| POST | `/books` | Create a book. `title` and `author` required; `year`, `isbn` optional. Returns 201 with `Location` header, 400 on invalid input |
| GET | `/books` | List all books; optional `?author=` case-insensitive substring filter |
| GET | `/books/{id}` | Get one book, 404 if missing |
| PUT | `/books/{id}` | Replace a book (same validation), 200 updated / 404 if missing |
| DELETE | `/books/{id}` | Delete a book, 204 on success / 404 if missing |

Example:

    curl -X POST localhost:5242/books -H 'Content-Type: application/json' \
      -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
    curl 'localhost:5242/books?author=herbert'
