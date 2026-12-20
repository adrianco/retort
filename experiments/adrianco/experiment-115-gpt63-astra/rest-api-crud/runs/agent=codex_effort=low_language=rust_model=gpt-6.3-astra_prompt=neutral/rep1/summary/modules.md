# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.rs | Axum HTTP server, route handlers, SQLite access, validation, error mapping | `main`, `app()`, `create`, `list`, `fetch`, `update`, `delete`, `validate`, `Db::run` |
| tests.rs | In-memory integration tests exercising the router via `tower::oneshot` | 4 test fns: `health`, `lifecycle`, `filter_by_author`, `required_fields` |

Lock/manifest/doc files excluded: `Cargo.toml`, `Cargo.lock`, `README.md`, `.gitignore`.
