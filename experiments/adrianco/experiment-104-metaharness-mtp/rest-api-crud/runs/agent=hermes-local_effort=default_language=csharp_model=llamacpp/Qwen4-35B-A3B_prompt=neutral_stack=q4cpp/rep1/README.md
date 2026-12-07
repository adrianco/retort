# Book API

A REST API service for managing a book collection, built with **ASP.NET Core**
(minimal APIs, .NET 11) and stored in **SQLite** via `Microsoft.Data.Sqlite`.

## Features

- Full CRUD for books (`POST`, `GET`, `PUT`, `DELETE` on `/books`)
- Author filtering on the list endpoint (`GET /books?author=...`,
  case-insensitive substring match)
- Input validation: `title` and `author` are required (400 with a JSON error
  otherwise); `year` and `isbn` are optional
- Appropriate HTTP status codes: 201 + `Location` on create, 200 on read and
  update, 204 on delete, 400 on validation failure, 404 on missing resources
- Health check at `GET /health` (200 when the database is reachable, 503 when
  it is not)
- 33 unit/integration tests (in-memory `WebApplicationFactory` + direct
  repository tests against temporary SQLite files)

## Project layout

```
BookApi/                  The web service
  Program.cs              Minimal-API endpoint definitions and DI wiring
  Models/Book.cs          Book / BookInput records
  Data/BookRepository.cs  SQLite repository (parameterised SQL)
BookApi.Tests/            xUnit test project
  ApiFixture.cs           Per-test in-memory host with an isolated SQLite file
  BooksApiTests.cs        HTTP-level integration tests
  HealthCheckTests.cs     Health endpoint tests (healthy + degraded)
  BookRepositoryTests.cs  Repository unit tests
```

## Prerequisites

- [.NET SDK 11.0](https://dotnet.microsoft.com/download) or later

## Setup and run

From the repository root:

```bash
dotnet build
dotnet run --project BookApi
```

The API starts on `http://localhost:5000` by default (or whatever
`ASPNETCORE_URLS` specifies). Data is persisted to `books.db` in the working
directory; the path can be changed with the `BookApi:DatabasePath` config key
or the `BookApi__DatabasePath` environment variable. The database file and its
schema are created automatically on first run.

To run on a specific port:

```bash
ASPNETCORE_URLS=http://localhost:5105 dotnet run --project BookApi
```

## Running the tests

```bash
dotnet test
```

All 33 tests should pass. Each integration test boots the real application in
memory against a fresh, GUID-named SQLite database, so tests are isolated and
order-independent.

## Endpoints

| Method | Path           | Description                                   | Success | Errors |
|--------|----------------|-----------------------------------------------|---------|--------|
| GET    | `/health`      | Health check                                  | 200     | 503 if the database is unreachable |
| POST   | `/books`       | Create a book                                 | 201 + `Location` | 400 if title/author missing |
| GET    | `/books`       | List books (optional `?author=` filter)       | 200     | — |
| GET    | `/books/{id}`  | Get one book                                  | 200     | 404 |
| PUT    | `/books/{id}`  | Replace a book                                | 200     | 400 invalid body, 404 unknown id |
| DELETE | `/books/{id}`  | Delete a book                                 | 204     | 404 |

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`year` and `isbn` may be `null` / omitted. On `PUT`, omitted optional fields
are cleared (full replacement semantics).

### Examples

Create a book:

```bash
curl -X POST http://localhost:5000/books \
  -H "Content-Type: application/json" \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}'
```

List books, optionally filtered by author (case-insensitive substring):

```bash
curl http://localhost:5000/books
curl "http://localhost:5000/books?author=herbert"
```

Get, update, delete:

```bash
curl http://localhost:5000/books/1
curl -X PUT http://localhost:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965}'
curl -X DELETE http://localhost:5000/books/1
```

Health check:

```bash
curl http://localhost:5000/health
```

Validation and not-found errors return JSON, e.g.:

```json
{ "error": "Title is required." }
```