# Architecture summary: BookApi (C# / ASP.NET Core minimal API)

## Modules

| File | Role |
|------|------|
| `BookApi/Program.cs` | Composition root + HTTP surface. Builds the web app, registers `BookRepository` as a singleton (lazy DB-path resolution from config), initializes the schema at startup, and maps the six routes + `/health`. Holds `ValidateBook`/`ToInput` helpers and `public partial class Program` so tests can host it. |
| `BookApi/Models/Book.cs` | Three records: `Book` (stored/returned), `BookRequest` (POST/PUT payload, all nullable), `BookInput` (validated + trimmed). Clean separation of wire vs. domain vs. storage shapes. |
| `BookApi/Data/BookRepository.cs` | SQLite data access via `Microsoft.Data.Sqlite`. Parameterised SQL, one short-lived connection per operation (safe to share as a singleton), auto-created schema, case-insensitive substring author filter, `CheckHealthAsync` for the health route. |
| `BookApi.Tests/` | xUnit: `BookApiFactory` (WebApplicationFactory hosting the real app against a per-run temp SQLite file), `ApiTestsBase` (per-test isolation), `BooksApiTests` (19 HTTP integration tests), `BookRepositoryTests` (5 unit tests). |

## Flow

Request → minimal-API route handler in `Program.cs` → `ValidateBook` (for POST/PUT) → `BookRepository` method → `Microsoft.Data.Sqlite` connection → `books.db`. Responses use `Results.*` for JSON + correct status codes (201 + Location, 200, 204, 400, 404, 503).

## Notes

- Persistence is real SQLite on disk (`books.db`), configurable via `BookApi:DatabasePath` / `BookApi__DatabasePath` / command-line.
- Author filter is a **case-insensitive substring** match — a deliberate choice beyond the under-specified `?author=` requirement, documented in the README.
- Test isolation is strong: each test gets a fresh temp DB file and in-process host; cleanup clears connection pools and deletes the file.
