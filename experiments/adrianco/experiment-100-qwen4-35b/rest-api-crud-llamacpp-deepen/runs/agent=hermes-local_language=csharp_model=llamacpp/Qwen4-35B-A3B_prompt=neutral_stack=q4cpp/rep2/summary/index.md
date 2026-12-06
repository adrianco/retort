# Summary: agent=hermes-local language=csharp model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 2

- **Shape:** ASP.NET Core minimal-API CRUD service (.NET 11) with SQLite via `Microsoft.Data.Sqlite`
- **Structure:** 3 source modules + 3 test files (25 tests)
- **Interfaces:** 6 HTTP routes / 0 CLI commands / 1 repository interface (6 methods)
- **Notable:** Clean repository abstraction behind `IBookRepository`; lazy DI factory reads the DB path from `IConfiguration` so tests inject isolated temp databases; parameterised SQL throughout; PUT implemented as full replacement by design.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
