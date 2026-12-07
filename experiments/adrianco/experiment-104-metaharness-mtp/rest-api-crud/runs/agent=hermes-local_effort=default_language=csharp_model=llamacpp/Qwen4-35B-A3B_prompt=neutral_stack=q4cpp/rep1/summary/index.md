# Summary: csharp · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

- **Shape:** ASP.NET Core minimal-API CRUD service (.NET 11) with SQLite via `Microsoft.Data.Sqlite`, repository pattern.
- **Structure:** 3 source modules + 4 test files (1 fixture, 3 test classes), 7 `.cs` files total.
- **Interfaces:** 6 HTTP routes (5 CRUD + health), 1 repository interface (7 methods), 2 record types.
- **Notable:** Explicit hand-rolled validation returning JSON `{error}`; connection-per-operation with parameterised SQL throughout; a genuine 503 health degradation path that is actually tested; 33 tests, 0 skips.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
