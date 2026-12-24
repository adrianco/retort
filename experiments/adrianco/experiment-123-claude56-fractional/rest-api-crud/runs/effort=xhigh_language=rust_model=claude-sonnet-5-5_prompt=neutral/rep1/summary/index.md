# Summary: effort=xhigh language=rust model=claude-sonnet-5-5 prompt=neutral · rep 1

- **Shape:** Rust axum 0.8 REST API over SQLite (rusqlite, bundled), async handlers with blocking-pool DB access.
- **Structure:** 6 source modules + 1 integration test file (`tests/api.rs`).
- **Interfaces:** 6 HTTP routes (+2 fallbacks) / 0 CLI commands / `app()` + `Db` library surface.
- **Notable:** Clean separation (handlers/models/db/error); validation collects all field problems at once; 405/413/404 fallbacks; tests include concurrency, SQL-injection-via-filter, file-reopen persistence, and a real TCP round-trip.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
