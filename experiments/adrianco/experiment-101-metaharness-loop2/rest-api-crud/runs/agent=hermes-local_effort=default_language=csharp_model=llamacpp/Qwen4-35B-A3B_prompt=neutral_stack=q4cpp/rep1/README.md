# Book API

A REST API service for managing a book collection, built with **ASP.NET Core
minimal APIs** (C#) and **SQLite** storage.

## Requirements

- .NET SDK (developed and tested on .NET 11; any modern SDK 8+ works)

## Project layout

```
BookApi/            the web service (ASP.NET Core minimal APIs + Microsoft.Data.Sqlite)
  Program.cs        endpoint definitions, validation, DI wiring
  Models/Book.cs    Book (stored/returned) and BookRequest (input) records
  Data/BookRepository.cs   SQLite repository (parameterised SQL, one connection per operation)
BookApi.Tests/      xUnit test suite
  ApiFixture.cs     per-test WebApplicationFactory with an isolated SQLite file
  BooksApiTests.cs  end-to-end HTTP integration tests
  BookRepositoryTests.cs  repository unit tests
BookApi.slnx        solution file
```

## Setup and run

From this directory:

```bash
# build
dotnet build

# run the API (listens on http://localhost:5298 per Properties/launchSettings.json)
dotnet run --project BookApi

# run all tests (29 tests: integration + unit)
dotnet test
```

Data is stored in a SQLite file (`books.db`, created automatically in the
service's working directory on first run; the schema is created at startup).
To use a different location, set the `BookApi:DatabasePath` configuration
key, e.g. via environment variable:

```bash
BookApi__DatabasePath=/tmp/mybooks.db dotnet run --project BookApi
```

## Endpoints

| Method | Path           | Description                                   | Success                                | Errors                    |
|--------|----------------|-----------------------------------------------|----------------------------------------|---------------------------|
| GET    | `/health`      | Health check (verifies the database is up)    | `200 {"status":"healthy"}`             | `503 {"status":"unhealthy"}` |
| POST   | `/books`       | Create a book                                 | `201` + `Location: /books/{id}` + book | `400 {"error":...}`       |
| GET    | `/books`       | List all books (`?author=` filter supported)  | `200` array of books                   | —                         |
| GET    | `/books/{id}`  | Get one book                                  | `200` book                             | `404 {"error":...}`       |
| PUT    | `/books/{id}`  | Replace a book                                | `200` updated book                     | `400` / `404`             |
| DELETE | `/books/{id}`  | Delete a book                                 | `204` (no body)                        | `404 {"error":...}`       |

### Book shape

```json
{ "id": 1, "title": "The Hobbit", "author": "J.R.R. Tolkien", "year": 1937, "isbn": "978-0547928227" }
```

`year` and `isbn` are optional (nullable); `title` and `author` are required
and must be non-empty after trimming. A `year` value, when provided, must be
between 1 and 2200. Non-numeric IDs (`/books/abc`) return `404`.

### Author filter

`GET /books?author=<text>` returns books whose author name contains `<text>`
as a case-insensitive substring. An empty `?author=` is ignored (returns all).

## Example requests

```bash
BASE=http://localhost:5298

# health
curl $BASE/health

# create
curl -X POST $BASE/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# list (with author filter)
curl $BASE/books
curl "$BASE/books?author=herbert"

# get / update / delete
curl $BASE/books/1
curl -X PUT $BASE/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE $BASE/books/1
```

## Validation and status codes

- `400 Bad Request` with `{"error": "..."}` when `title` or `author` is
  missing/blank, when `year` is out of range, or when the JSON body cannot be
  parsed (e.g. `"year": "abc"`).
- `404 Not Found` with `{"error": "..."}` for missing books (including a
  second `DELETE` of the same ID).
- `201 Created` with a `Location` header on successful creation.
- `204 No Content` on successful deletion.

## Tests

`dotnet test` runs 29 tests:

- **Integration** (`BooksApiTests`): real HTTP calls against the app via
  `WebApplicationFactory`, covering health, CRUD, validation errors, the
  author filter, 404s, and status codes. Each test gets its own isolated
  SQLite database, so tests are order-independent.
- **Unit** (`BookRepositoryTests`): direct tests of the SQLite repository
  (round-tripping, ID assignment, filtering, update/delete semantics,
  health-check failure on an unreachable database).