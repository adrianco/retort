# Summary: effort=xhigh_language=rust_model=claude-opus-5-5_prompt=neutral · rep 1

- **Shape:** Rust axum 0.8 REST API over an embedded SQLite store (rusqlite, bundled), async handlers with blocking DB calls offloaded to `spawn_blocking`.
- **Structure:** 7 source modules + 1 integration-test file; clean separation (router / handlers / validation / db / models / error).
- **Interfaces:** 7 HTTP routes (health + full CRUD + author filter) plus 404/405 fallbacks; `books` table with author index and WAL mode.
- **Notable:** collects all validation errors at once; distinguishes absent vs. explicit-null fields on update; escapes `LIKE` wildcards; PATCH accepted as a PUT alias; graceful shutdown on SIGTERM/Ctrl-C; mutex-poison recovery. 31 tests total (15 HTTP e2e + 16 unit), zero skipped.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
