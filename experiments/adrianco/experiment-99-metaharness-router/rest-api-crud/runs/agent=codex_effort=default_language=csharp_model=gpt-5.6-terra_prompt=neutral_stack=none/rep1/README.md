# Book Collection API

A small ASP.NET Core REST service backed by SQLite.

## Run

Requires the .NET 10 SDK or newer.

```bash
dotnet run --project BookCollection.Api
```

The API listens on the URL printed by ASP.NET Core (normally `http://localhost:5000`). Data is persisted in `BookCollection.Api/books.db`.

## Endpoints

- `GET /health`
- `POST /books` — JSON body: `title` and `author` are required; `year` and `isbn` are optional.
- `GET /books?author=Name`
- `GET /books/{id}`
- `PUT /books/{id}`
- `DELETE /books/{id}`

Example:

```bash
curl -X POST http://localhost:5000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Kindred","author":"Octavia Butler","year":1979}'
```

## Test

```bash
dotnet test
```
