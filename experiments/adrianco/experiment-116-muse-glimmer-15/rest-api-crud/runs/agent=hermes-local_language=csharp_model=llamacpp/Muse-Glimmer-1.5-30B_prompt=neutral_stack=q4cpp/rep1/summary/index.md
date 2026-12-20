# Summary: agent=hermes-local language=csharp model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** ASP.NET Core 11 minimal-API CRUD service with SQLite persistence via `Microsoft.Data.Sqlite`.
- **Structure:** 3 source modules (host, models, repository) + 1 test file with 2 test classes.
- **Interfaces:** 6 HTTP routes (5 CRUD + health), 1 repository class with 6 methods, 1 SQLite table.
- **Notable:** Clean separation of host/model/repository; parameterized SQL throughout; tests use `WebApplicationFactory` with an isolated per-test temp DB and also exercise the repository directly for persistence.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
