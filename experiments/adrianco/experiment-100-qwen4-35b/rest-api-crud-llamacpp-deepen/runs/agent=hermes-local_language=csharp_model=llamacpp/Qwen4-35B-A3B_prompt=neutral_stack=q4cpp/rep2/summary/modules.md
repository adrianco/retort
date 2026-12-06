# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookApi/Program.cs | ASP.NET Core minimal-API host; DI wiring and all route handlers | top-level statements, `Validate()`, `public partial class Program` |
| BookApi/Models/Book.cs | Domain and request DTO records | `Book`, `BookRequest` |
| BookApi/Data/BookRepository.cs | SQLite data access (parameterised SQL, one connection per op, schema auto-create) | `IBookRepository`, `BookRepository` |
| BookApi.Tests/IsolatedApiFixture.cs | Per-test `WebApplicationFactory` with a temp SQLite DB | `IsolatedApiFixture` |
| BookApi.Tests/BookApiIntegrationTests.cs | End-to-end HTTP integration tests | 20 `[Fact]`/`[Theory]` tests |
| BookApi.Tests/BookRepositoryTests.cs | Repository unit tests | 5 `[Fact]` tests |
