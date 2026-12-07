# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookApi/Program.cs | ASP.NET Core minimal-API host; wires the repository and maps all HTTP routes | top-level statements, `ValidateBookInput`, `public partial class Program` |
| BookApi/Models/Book.cs | Record types for the persisted entity and the write payload | `Book`, `BookInput` |
| BookApi/Data/BookRepository.cs | SQLite-backed storage with parameterised SQL, connection-per-operation | `IBookRepository`, `BookRepository` (`Initialize`, `Create`, `GetAll`, `GetById`, `Update`, `Delete`, `Ping`) |
| BookApi.Tests/ApiFixture.cs | Base fixture booting the app in-memory with a fresh GUID-named SQLite file per test | `ApiFixture` |
| BookApi.Tests/BooksApiTests.cs | HTTP integration tests over `WebApplicationFactory<Program>` | 21 `[Fact]` tests, `ApiError`, `Sample`, `CreateAsync` |
| BookApi.Tests/HealthCheckTests.cs | Health endpoint happy-path + 503 degraded-DB path | 2 `[Fact]` tests |
| BookApi.Tests/BookRepositoryTests.cs | Direct repository unit tests against temp SQLite files | 10 `[Fact]` tests |
