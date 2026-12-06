# Book Collection REST API

A REST API service for managing a book collection, built with **C# / ASP.NET Core
(Minimal APIs)** and stored in **SQLite** via `Microsoft.Data.Sqlite`.

## Requirements met

| Requirement | Implementation |
|---|---|
| `POST /books` | Creates a book (title, author, year, isbn) → `201 Created` + `Location` header |
| `GET /books` | Lists all books; supports `?author=` filter (case-insensitive substring match) |
| `GET /books/{id}` | Fetches one book → `200`, or `404` if unknown |
| `PUT /books/{id}` | Replaces a book → `200`, or `404` / `400` |
| `DELETE /books/{id}` | Removes a book → `204`, or `404` if unknown |
| `GET /health` | Health check → `200 {"status":"healthy"}` (verifies DB connectivity; `503` otherwise) |
| SQLite storage | `Books` table created automatically on startup (`Microsoft.Data.Sqlite`) |
| Input validation | `title` and `author` are required; invalid input → `400` with `{"errors":[...]}` |

JSON responses use camelCase property names. Errors are returned as JSON:
`{"error": "..."}` for not-found, `{"errors": ["..."]}` for validation failures.

## Project layout

```
.
├── BookApi.sln
├── src/BookApi/            # ASP.NET Core Minimal API service
│   ├── Program.cs          # endpoint definitions and wiring
│   ├── Models/Book.cs      # Book entity + BookInput DTO with validation
│   └── Data/BookRepository.cs  # SQLite data access
└── tests/BookApi.Tests/    # xUnit unit + integration tests
    ├── BookApiFactory.cs         # in-memory host with a scratch SQLite DB
    ├── BooksApiTests.cs          # end-to-end HTTP tests (all endpoints)
    └── BookInputValidationTests.cs # unit tests for validation rules
```

## Prerequisites

- [.NET SDK 11.0](https://dotnet.microsoft.com/download) or later

## Setup and run

From the repository root:

```bash
# Build
dotnet build

# Run the API (defaults to http://localhost:5011 via launchSettings,
# or http://localhost:5000 with `dotnet run --project src/BookApi --no-launch-profile`)
dotnet run --project src/BookApi
```

The SQLite database file (`books.db`) is created automatically in the
application directory on first run. To use a different location, set the
`BookDb` configuration key, e.g.:

```bash
BookDb="Data Source=/tmp/books.db" dotnet run --project src/BookApi
```

## Running the tests

```bash
dotnet test
```

The integration tests boot the real application in-memory (`WebApplicationFactory`)
against a private temporary SQLite database, so they never touch development data.

## API reference

### `GET /health`

Returns `200` with `{"status":"healthy"}` when the service and database are up.

### `POST /books`

Create a book. `title` and `author` are required; `year` and `isbn` are optional.

```bash
curl -X POST http://localhost:5011/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'
```

`201 Created` with the stored book (including its generated `id`) and a
`Location: /books/{id}` header. `400` with `{"errors":[...]}` when validation fails.

### `GET /books`

List all books, optionally filtered by author (case-insensitive substring match):

```bash
curl 'http://localhost:5011/books?author=tolkien'
```

### `GET /books/{id}`

Fetch a single book. `200` with the book, or `404` if it does not exist.

### `PUT /books/{id}`

Replace a book (full update; `title` and `author` required in the body).
`200` with the updated book, `404` if unknown, `400` if validation fails.

```bash
curl -X PUT http://localhost:5011/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit, or There and Back Again","author":"J.R.R. Tolkien","year":1937}'
```

### `DELETE /books/{id}`

Delete a book. `204 No Content` on success, `404` if unknown.
