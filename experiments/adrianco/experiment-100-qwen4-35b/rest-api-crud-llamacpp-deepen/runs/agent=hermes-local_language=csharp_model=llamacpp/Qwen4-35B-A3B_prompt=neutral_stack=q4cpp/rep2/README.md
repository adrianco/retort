# Book API

A REST API for managing a book collection, built with **ASP.NET Core** (minimal APIs,
.NET 11) and **SQLite** via `Microsoft.Data.Sqlite`.

## Requirements

- [.NET SDK](https://dotnet.microsoft.com/download) 11.0 or newer

## Project layout

```
BookApi/                 Web API (ASP.NET Core minimal APIs)
  Program.cs             Endpoint definitions and DI wiring
  Models/Book.cs         Book / BookRequest records
  Data/BookRepository.cs SQLite data access (parameterised SQL, one connection per operation)
BookApi.Tests/           xUnit test suite
  IsolatedApiFixture.cs  Per-test WebApplicationFactory with a temp SQLite database
  BookApiIntegrationTests.cs  End-to-end HTTP tests
  BookRepositoryTests.cs      Repository unit tests
```

## Setup and run

```bash
# from the repository root
dotnet build
dotnet run --project BookApi
```

The API starts on `http://localhost:5000` (or the port shown in the launch output;
override with `--urls`, e.g. `dotnet run --project BookApi -- --urls http://localhost:5199`).

Data is stored in a SQLite file (`books.db` by default, created on first use in the
project directory). The location is configurable via the `BookApi:DatabasePath`
app setting, the `BookApi__DatabasePath` environment variable, or `--BookApi:DatabasePath`.

## Endpoints

| Method | Route          | Description                          | Success                    | Errors                     |
|--------|----------------|--------------------------------------|----------------------------|----------------------------|
| GET    | `/health`      | Health check (pings the database)    | `200 {"status":"healthy"}` | `503` if the DB is down    |
| POST   | `/books`       | Create a book                        | `201` + `Location` header  | `400` validation error     |
| GET    | `/books`       | List all books (`?author=` filter)   | `200` array                | —                          |
| GET    | `/books/{id}`  | Get one book                         | `200` book                 | `404` not found            |
| PUT    | `/books/{id}`  | Replace a book                       | `200` updated book         | `400` / `404`              |
| DELETE | `/books/{id}`  | Delete a book                        | `204`                      | `404` not found            |

Book JSON shape:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593" }
```

### Rules

- `title` and `author` are **required** on POST and PUT (whitespace-only counts as
  missing); violations return `400 {"error": "..."}`.
- `year` and `isbn` are optional. PUT is a full replacement: omitting them clears them.
- A non-numeric `year` in the request body is rejected with `400`.
- `?author=` filters books by a **case-insensitive substring** of the author name.
- Non-numeric ids (e.g. `/books/abc`) return `404`.
- Errors are always JSON: `{"error": "<message>"}`.

## Example session

```bash
curl -i http://localhost:5000/health

curl -i -X POST http://localhost:5000/books \
  -H "Content-Type: application/json" \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

curl -i -X POST http://localhost:5000/books \
  -H "Content-Type: application/json" \
  -d '{"title":"Neuromancer","author":"William Gibson","year":1984}'

curl -i "http://localhost:5000/books?author=gibson"
curl -i http://localhost:5000/books/1

curl -i -X PUT http://localhost:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"Dune (Revised)","author":"Frank Herbert","year":2021}'

curl -i -X DELETE http://localhost:5000/books/1
```

## Tests

25 tests (20 integration + 5 unit). Integration tests spin up the real app with
`WebApplicationFactory` against a fresh temporary SQLite database per test, so they
are isolated and order-independent.

```bash
dotnet test
```