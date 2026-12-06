# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/BookApi/Program.cs | ASP.NET Core Minimal API host; wires repository and declares all HTTP endpoints | top-level statements, `public partial class Program` |
| src/BookApi/Models/Book.cs | Domain entity and request DTO with validation | `Book`, `BookInput`, `BookInput.Validate()`, `BookInput.ToBook()` |
| src/BookApi/Data/BookRepository.cs | SQLite data access (schema init, CRUD, author filter, health ping) | `BookRepository`, `Initialize()`, `GetAll()`, `GetById()`, `Create()`, `Update()`, `Delete()`, `DeleteAll()`, `Ping()` |
| src/BookApi/BookApi.csproj | Web SDK project targeting net11.0; Microsoft.Data.Sqlite 11.0.0 | — |
| tests/BookApi.Tests/BookApiFactory.cs | WebApplicationFactory booting the app against a scratch SQLite file | `BookApiFactory`, `ConnectionString` |
| tests/BookApi.Tests/BooksApiTests.cs | End-to-end HTTP integration tests over all endpoints | 16 `[Fact]` test methods |
| tests/BookApi.Tests/BookInputValidationTests.cs | Pure unit tests for validation/trimming rules | 5 `[Fact]` test methods |
| tests/BookApi.Tests/BookApi.Tests.csproj | xUnit test project; Microsoft.AspNetCore.Mvc.Testing 11.0.0 | — |
