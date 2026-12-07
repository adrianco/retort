# Book API

A REST API service for managing a book collection, built with **C# / ASP.NET Core** (minimal APIs) and **SQLite** storage.

## Features

- Full CRUD for books: create, list (with optional `?author=` filter), get by id, update, delete
- SQLite embedded database (file created automatically on first run)
- JSON responses with appropriate HTTP status codes
- Input validation: `title` and `author` are required (non-empty)
- Health check endpoint: `GET /health`
- Parameterised SQL throughout (no SQL injection surface)

## Requirements

- [.NET 11 SDK](https://dotnet.microsoft.com/download) (verified with 11.0.100)

## Project layout

```
.
├── BookApi.slnx                  # Solution file
├── BookApi/                      # The web service
│   ├── Program.cs                # Minimal API endpoints + wiring
│   ├── Models/Book.cs            # Book / BookInput records
│   ├── Data/BookRepository.cs    # SQLite repository (parameterised SQL)
│   ├── appsettings.json          # Configuration (database path, logging)
│   └── Properties/launchSettings.json
└── BookApi.Tests/                # xUnit test project
    ├── BookApiFactory.cs         # WebApplicationFactory with per-test throwaway DB
    ├── BooksApiTests.cs          # 20 HTTP integration tests
    └── BookRepositoryTests.cs    # 9 repository unit tests
```

## Run

From the workspace root:

```bash
dotnet run --project BookApi
```

The service listens on `http://localhost:5194` (see `BookApi/Properties/launchSettings.json`). The SQLite database file `books.db` is created in the working directory on first run — no manual setup needed.

To use a different database file or port:

```bash
# Override the database path (config key BookApi:DatabasePath)
BookApi__DatabasePath=/path/to/my-books.db dotnet run --project BookApi

# Override the URL
ASPNETCORE_URLS=http://localhost:6000 dotnet run --project BookApi
```

You can also change `BookApi:DatabasePath` in `BookApi/appsettings.json`.

## Test

```bash
dotnet test
```

29 tests (20 integration + 9 unit) run in-process against a fresh temporary SQLite database per test, so they are fully isolated and order-independent.

## API reference

All responses are JSON. Error responses have the shape `{"error": "<message>"}`.

| Method | Path             | Description                              | Success | Errors |
|--------|------------------|------------------------------------------|---------|--------|
| GET    | `/health`        | Health check                             | 200 `{"status":"healthy"}` | 503 if the database is unreachable |
| POST   | `/books`         | Create a book                            | 201 + `Location: /books/{id}` | 400 validation |
| GET    | `/books`         | List all books, optional `?author=` filter | 200 (array, possibly empty) | — |
| GET    | `/books/{id}`    | Get one book                             | 200     | 404 not found |
| PUT    | `/books/{id}`    | Replace a book (full update)             | 200     | 400 validation, 404 not found |
| DELETE | `/books/{id}`    | Delete a book                            | 204     | 404 not found |

### Book model

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

- `title` (string, **required**) — non-empty
- `author` (string, **required**) — non-empty
- `year` (integer, optional)
- `isbn` (string, optional)
- `id` is assigned by the database (auto-increment)

### Examples

```bash
# Health check
curl http://localhost:5194/health

# Create
curl -X POST http://localhost:5194/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}'

# List all / filter by author (case-insensitive substring match)
curl http://localhost:5194/books
curl "http://localhost:5194/books?author=tolkien"

# Get one
curl http://localhost:5194/books/1

# Update (full replacement — title and author remain required)
curl -X PUT http://localhost:5194/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}'

# Delete
curl -X DELETE http://localhost:5194/books/1
```

### Validation rules

- `POST`/`PUT` require a JSON body; `title` and `author` must be present and non-blank, otherwise `400` with an explanatory `error` message.
- A non-integer `year` is rejected with `400` by model binding.
- Non-numeric or unknown ids on `GET`/`PUT`/`DELETE /books/{id}` return `404`.

## Design notes

- **Storage**: SQLite via `Microsoft.Data.Sqlite`. One table (`Books`), schema created with `CREATE TABLE IF NOT EXISTS` at startup. Every statement is parameterised.
- **Structure**: thin minimal-API endpoints over an `IBookRepository` abstraction, registered in DI. The repository opens a connection per operation, which keeps it simple and testable.
- **Tests**: integration tests use `WebApplicationFactory<Program>` with an in-memory config override pointing at a GUID-named temp database file per test; unit tests exercise the repository directly. Both clean up their database files afterwards.