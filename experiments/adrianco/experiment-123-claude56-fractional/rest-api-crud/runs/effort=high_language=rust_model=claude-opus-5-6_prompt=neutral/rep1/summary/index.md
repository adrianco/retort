# Summary: effort=high language=rust model=claude-opus-5-6 prompt=neutral · rep 1

- **Shape:** Rust axum 0.8 REST API over SQLite (rusqlite, bundled), async with blocking DB offloaded via `spawn_blocking`.
- **Structure:** 6 source modules (main, lib, api, model, store, error) + 1 integration test file.
- **Interfaces:** 6 HTTP routes (+ 404/405 fallbacks), one `books` SQLite table, a small re-exported library API.
- **Notable:** Clean module separation by concern; validation collects all field errors; case-insensitive author filter; graceful shutdown; persistence verified by a reopen-the-DB test. Among the more complete/idiomatic small-API implementations.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
