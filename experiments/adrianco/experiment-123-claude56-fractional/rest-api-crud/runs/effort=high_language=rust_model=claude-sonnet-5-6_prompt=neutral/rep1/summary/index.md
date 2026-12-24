# Summary: effort=high language=rust model=claude-sonnet-5-6 prompt=neutral · rep 1

- **Shape:** Rust axum 0.8 REST API over SQLite (`rusqlite`, bundled), async with blocking-pool DB access.
- **Structure:** 5 source modules + 1 integration test file (8 tests).
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter); clean library API (`app`, `Db`, `BookInput::validate`).
- **Notable:** Idiomatic separation (router / persistence / model / error). `UPDATE ... RETURNING` and `INSERT ... RETURNING` avoid extra round-trips; `Option`-based `BookInput` yields readable 400s instead of deserialization errors; centralized `ApiError` maps axum rejections to consistent JSON; graceful shutdown on SIGTERM/Ctrl-C; edition 2024.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
