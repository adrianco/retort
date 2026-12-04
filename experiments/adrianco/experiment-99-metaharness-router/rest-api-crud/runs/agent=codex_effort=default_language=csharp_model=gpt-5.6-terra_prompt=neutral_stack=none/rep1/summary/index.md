# Summary: agent=codex_effort=default_language=csharp_model=gpt-5.6-terra_prompt=neutral_stack=none · rep 1

- **Shape:** ASP.NET Core Minimal API (net11.0) with EF Core + SQLite persistence.
- **Structure:** 4 source modules + 1 test module (5 xUnit integration tests).
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter); no CLI, no library API.
- **Notable:** Clean idiomatic minimal-API layering (DTO vs. entity, `AsNoTracking()` reads, int route constraints, author index). Uses `Database.EnsureCreated()` rather than migrations; tests isolate state with a per-run temp SQLite file via `WebApplicationFactory`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
