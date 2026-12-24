# Summary: effort=low_language=rust_model=claude-sonnet-5-6_prompt=neutral · rep 1

- **Shape:** axum 0.8 REST API over SQLite (rusqlite, bundled) with a single mutex-guarded connection.
- **Structure:** 5 source modules, 1 test file (5 integration tests).
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); one exported `app()` builder.
- **Notable:** idiomatic error handling via an `ApiError` enum with 400/404/405/415/422/500 mapping including parse-rejection conversions; blocking DB work correctly offloaded with `spawn_blocking`; `INSERT/UPDATE ... RETURNING *` avoids follow-up reads. Compact for a low-effort run.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
