# Book API

REST API for managing a book collection, built with ASP.NET Core (minimal APIs)
and persisted to SQLite via `Microsoft.Data.Sqlite`.

## Prerequisites

- .NET SDK 11 (or newer compatible SDK)

## Setup

```bash
dotnet restore
```

## Run

```bash
dotnet run --project BookApi
```

The API listens on the URL printed at startup (Development: see
`BookApi/Properties/launchSettings.json`). Data is stored
in `books.db` in the `BookApi` directory; override it with
`BookApi:DatabasePath` in `appsettings.json` or the
`BookApi__DatabasePath` environment variable.

## Test

```bash
dotnet test
```

Integration tests spin up the app per test with an isolated temporary SQLite
database (`WebApplicationFactory<Program>`).

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check; `200 {"status":"ok"}` or `503` if the DB is unreachable |
| POST | `/books` | Create a book — `201` with `Location`, `400` if title/author missing |
| GET | `/books` | List books; optional `?author=` case-insensitive substring filter |
| GET | `/books/{id}` | Get one book — `200` or `404` |
| PUT | `/books/{id}` | Replace a book — `200`, `400`, or `404` |
| DELETE | `/books/{id}` | Delete a book — `204` or `404` |

Book JSON: `{"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}`.
`title` and `author` are required (non-empty); `year` (0–2100) and `isbn` are optional.

Example:

```bash
curl -s -X POST localhost:5011/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'
curl -s 'localhost:5011/books?author=frank'
```

## Layout

- `BookApi/Program.cs` — minimal-API endpoints and validation
- `BookApi/Models/Book.cs` — `Book` / `BookInput` records
- `BookApi/Data/BookRepository.cs` — parameterised SQLite access
- `BookApi.Tests/BookApiTests.cs` — integration tests
