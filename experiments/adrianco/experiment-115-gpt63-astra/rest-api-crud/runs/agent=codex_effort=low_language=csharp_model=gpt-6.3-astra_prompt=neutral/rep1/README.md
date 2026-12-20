# Book collection API

Install the .NET 11 SDK. From the workspace root, run

```sh
dotnet build
dotnet run --no-build --urls http://localhost:5000
```

The service creates SQLite tables on startup. Data persists in books.db in the working directory. Set the BooksDb environment variable to choose another file.

```sh
curl -i http://localhost:5000/books -H 'Content-Type: application/json' \
  -d '{"title":"Emma","author":"Jane Austen","year":1815,"isbn":"9780141439587"}'
curl 'http://localhost:5000/books?author=Jane%20Austen'
```

| Route | Result |
| --- | --- |
| GET /health | 200 with service status |
| POST /books | 201 with created book and Location header |
| GET /books | 200 with books in ID order. Optional author query uses exact matching with SQLite NOCASE (ASCII case insensitive). |
| GET /books/{id} | 200 with book |
| PUT /books/{id} | 200 with replacement book |
| DELETE /books/{id} | 204 with empty body |

POST and PUT require nonblank title and author strings. Invalid input returns 400. The integer year and string isbn default to null when omitted, including on replacement. Missing IDs return 404.

## Integration tests

Run `dotnet test` from the root or `dotnet run --project tests` to invoke the integration executable directly. The test executable uses ASP.NET Core TestServer and a temporary SQLite file. It prints five PASS lines covering health, validation, CRUD, filtering, and persistence across restarts and exits with a nonzero status on failure.
