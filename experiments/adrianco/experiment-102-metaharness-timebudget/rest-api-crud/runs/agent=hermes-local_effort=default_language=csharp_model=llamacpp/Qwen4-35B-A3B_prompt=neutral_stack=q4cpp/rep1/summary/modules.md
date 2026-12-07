# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookApi/Program.cs | ASP.NET Core minimal API: route handlers + input validation | top-level statements, `ValidateBookInput`, `public partial class Program` |
| BookApi/Models/Book.cs | Domain + payload records | `Book` (record), `BookInput` (record) |
| BookApi/Data/BookRepository.cs | SQLite persistence, parameterised SQL, schema init | `IBookRepository`, `BookRepository` |
| BookApi/appsettings.json | Config, incl. `BookApi:DatabasePath` | (config) |
| BookApi.Tests/BookApiFactory.cs | WebApplicationFactory with per-instance throwaway SQLite DB | `BookApiFactory` |
| BookApi.Tests/BooksApiTests.cs | HTTP integration tests | 20 `[Fact]` methods |
| BookApi.Tests/BookRepositoryTests.cs | Repository unit tests | 9 `[Fact]` methods |
