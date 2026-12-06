# Summary: agent=hermes-local_language=rust_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp · rep 2

- **Shape:** Rust axum 0.8 REST API with rusqlite (bundled SQLite), lib + thin bin split
- **Structure:** 6 source modules (`main`, `lib`, `handlers`, `models`, `store`, `error`), 1 integration test file
- **Interfaces:** 6 HTTP routes / 0 CLI commands / exported `app()`, `AppState`, `store::{init,create,list,get,update,delete}`
- **Notable:** JSON bodies and `{id}` path segments are parsed manually (not via axum extractors) so every 400 is a JSON error; author filter is a LIKE-escaped case-insensitive substring match

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
