# Summary: rust · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Rust REST API — Axum 0.7 + rusqlite (bundled SQLite) + Tokio.
- **Structure:** 2 source modules (`lib.rs`, `main.rs`) + 1 test file (`tests/api.rs`), lib/bin split so tests drive the router directly.
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter); 2 exported functions (`create_app`, `init_db`).
- **Notable:** Clean lib/bin separation lets integration tests construct the router with a per-test temp DB; validation trims blanks and range-checks `year`; a dedicated persistence test reopens the same DB file to prove on-disk storage. Single `Mutex<Connection>` serializes all DB access.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
