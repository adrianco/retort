# Summary: csharp · hermes-local · llamacpp/Qwen4-35B-A3B · neutral · q4cpp · rep 1

- **Shape:** ASP.NET Core Minimal API (C#, .NET 11) with a hand-rolled SQLite repository via Microsoft.Data.Sqlite.
- **Structure:** 3 source modules + 1 project file; 2 test files (+ factory) across 1 test project.
- **Interfaces:** 6 HTTP routes (5 CRUD + health); 1 `Books` table; `BookRepository` with 8 public methods.
- **Notable:** Clean layering (Program/Models/Data), parameterized SQL with escaped `LIKE` wildcards for the case-insensitive author filter, connection-per-operation, `200`/`503` health degradation path, 21 tests (16 HTTP integration + 5 unit) all passing. Uses the new `.slnx` solution format.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
