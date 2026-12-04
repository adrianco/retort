# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookCollection.Api/Program.cs | Minimal-API host: DbContext wiring, EnsureCreated, all route handlers, validation helpers | top-level statements, `Validate()`, `ToBook()`, `NormalizeOptional()`, `public partial class Program` |
| BookCollection.Api/Models/Book.cs | EF Core entity persisted to SQLite | `Book` (Id, Title, Author, Year?, Isbn?) |
| BookCollection.Api/Models/BookRequest.cs | Request DTO for create/update | `BookRequest` (Title?, Author?, Year?, Isbn?) |
| BookCollection.Api/Data/BookDbContext.cs | EF Core context + model config (required fields, author index) | `BookDbContext`, `Books` DbSet |
| BookCollection.Api.Tests/BooksApiTests.cs | xUnit integration tests via WebApplicationFactory with per-run temp SQLite db | `BooksApiTests` (5 `[Fact]`), `BooksApiFactory` |
