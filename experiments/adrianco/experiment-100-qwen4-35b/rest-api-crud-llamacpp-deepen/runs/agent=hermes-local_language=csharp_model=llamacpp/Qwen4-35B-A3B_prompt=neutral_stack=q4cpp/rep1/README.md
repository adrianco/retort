# Book Collection REST API

A REST API service for managing a book collection, built with **C# / ASP.NET Core** (minimal API) and **SQLite** storage via `Microsoft.Data.Sqlite`.

## Requirements

- [.NET SDK 11.0](https://dotnet.microsoft.com/download) or later

## Project layout

```
BookApi/                  ASP.NET Core web application
  Program.cs              Endpoint definitions, validation, DI wiring
  Models/Book.cs          Book, BookRequest, BookInput records
  Data/BookRepository.cs  SQLite data access (parameterised SQL, one connection per operation)
  appsettings.json        Configuration (database path, logging)
BookApi.Tests/            xUnit test project
  BookApiFactory.cs       In-process test host with a private SQLite file per run
  ApiTestsBase.cs         Per-test isolation base class
  BooksApiTests.cs        19 HTTP integration tests
  BookRepositoryTests.cs  5 repository unit tests
BookApi.slnx
```

## Setup and run

```bash
dotnet build
dotnet run --project BookApi
```

The API starts on the URL printed in the console (e.g. `http://localhost:5000`).
Data is stored in `books.db` (created automatically in the application directory) — SQLite, so there is no server to install.

To use a different database file, set the `BookApi:DatabasePath` configuration key, e.g.:

```bash
dotnet run --project BookApi -- BookApi:DatabasePath=/tmp/my-books.db
# or
BookApi__DatabasePath=/tmp/my-books.db dotnet run --project BookApi
```

## Endpoints

| Method | Path            | Description                                             | Success | Errors              |
|--------|-----------------|---------------------------------------------------------|---------|---------------------|
| GET    | `/health`       | Health check (verifies database connectivity)           | 200     | 503 if DB unreachable |
| POST   | `/books`        | Create a book                                           | 201 + `Location` | 400 invalid input |
| GET    | `/books`        | List all books; optional `?author=` filter              | 200     | —                   |
| GET    | `/books/{id}`   | Get one book                                            | 200     | 404 not found       |
| PUT    | `/books/{id}`   | Replace a book (full update)                            | 200     | 400 / 404           |
| DELETE | `/books/{id}`   | Delete a book                                           | 204     | 404 not found       |

### Book representation

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

`year` and `isbn` are optional; `title` and `author` are required (non-empty after trimming).
Invalid requests return `400` with a JSON body: `{"error": "Field 'title' is required and must be a non-empty string."}`.
Missing resources return `404` with `{"error": "Book with id {id} was not found."}`.

The `?author=` filter is a case-insensitive substring match, e.g. `/books?author=tolkien`.

### Example requests

```bash
# Health check
curl http://localhost:5000/health

# Create
curl -X POST http://localhost:5000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}'

# List all / filter by author
curl http://localhost:5000/books
curl 'http://localhost:5000/books?author=tolkien'

# Get one
curl http://localhost:5000/books/1

# Update
curl -X PUT http://localhost:5000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'

# Delete
curl -X DELETE http://localhost:5000/books/1
```

## Tests

24 tests (19 integration tests against the real HTTP stack via `WebApplicationFactory`,
plus 5 unit tests for the repository). Each test runs against its own temporary SQLite
database, so tests are isolated and order-independent.

```bash
dotnet test
```

Expected output: `Passed! - Failed: 0, Passed: 24`.

## Implementation notes

- **Framework**: ASP.NET Core minimal APIs (no MVC controllers), .NET 11.
- **Storage**: SQLite through `Microsoft.Data.Sqlite`; schema is created on startup
  (`CREATE TABLE IF NOT EXISTS`). All queries are parameterised.
- **Validation**: `title` and `author` must be non-empty; values are trimmed before storage.
  A non-numeric `year` is rejected by JSON binding with a 400.
- **Status codes**: 201 with `Location` on create, 200 on read/update, 204 on delete,
  400 on validation failure, 404 on missing book, 503 on unhealthy database.
- **Concurrency**: the repository opens a short-lived connection per operation and is
  registered as a singleton; SQLite serialises writes safely.
