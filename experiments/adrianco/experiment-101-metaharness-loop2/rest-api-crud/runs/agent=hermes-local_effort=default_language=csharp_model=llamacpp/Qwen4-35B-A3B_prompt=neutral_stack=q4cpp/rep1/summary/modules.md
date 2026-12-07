# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookApi/Program.cs | Host setup, DI wiring, all 6 endpoint handlers, request validation | top-level statements, `ValidateRequest()`, `public partial class Program` |
| BookApi/Models/Book.cs | Data records | `Book` (stored/returned), `BookRequest` (input) |
| BookApi/Data/BookRepository.cs | SQLite persistence, parameterised SQL, connection-per-operation | `IBookRepository`, `BookRepository`, `InitializeAsync/InsertAsync/GetAllAsync/GetByIdAsync/UpdateAsync/DeleteAsync/HealthCheckAsync` |
| BookApi.Tests/ApiFixture.cs | Per-test `WebApplicationFactory` with an isolated SQLite file | `ApiFixture`, `Client` |
| BookApi.Tests/BooksApiTests.cs | End-to-end HTTP integration tests | 21 `[Fact]` tests |
| BookApi.Tests/BookRepositoryTests.cs | Repository unit tests | 8 `[Fact]` tests |
