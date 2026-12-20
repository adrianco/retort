# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| BookApi/Program.cs | Minimal-API host: endpoint mapping, validation helpers, DI wiring | top-level statements, `Validate`, `BadRequest`, `NotFound`, `public partial class Program` |
| BookApi/Models/Book.cs | Record types for the domain and request/response DTOs | `Book`, `BookRequest`, `BookInput` |
| BookApi/Data/BookRepository.cs | SQLite persistence: schema init + CRUD with parameterized queries | `BookRepository`, `Ping`, `GetAll`, `GetById`, `Create`, `Update`, `Delete` |
| BookApi/appsettings.json | Default configuration | — |
| BookApi/appsettings.Development.json | Development configuration overrides | — |
| BookApi/Properties/launchSettings.json | Local launch profile (port 5242) | — |
| BookApi.Tests/BooksApiTests.cs | 9 HTTP integration tests + 2 repository persistence tests | `BooksApiTests`, `BookRepositoryTests` |
