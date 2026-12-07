# Summary: csharp · llamacpp/Qwen4-35B-A3B · q4cpp · neutral · rep 1

- **Shape:** ASP.NET Core minimal API (net11.0) with SQLite via `Microsoft.Data.Sqlite`, repository pattern.
- **Structure:** 3 source modules + config, 2 test files (29 xUnit tests: 20 HTTP integration + 9 repository unit).
- **Interfaces:** 6 HTTP routes (5 CRUD on `/books` + `/health`), 1 repository interface with 7 methods, 1 SQLite table.
- **Notable:** Parameterised SQL throughout; config-driven DB path enabling clean test isolation (throwaway GUID-named DB per factory/test); case-insensitive substring author filter; 29 tests far exceeds the ≥3 asked. Route constraint `{id:int}` with a `long` handler param is the only mild mismatch.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
