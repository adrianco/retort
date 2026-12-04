# Summary: rest-api-crud (rust · claude-code · claude-haiku-5-5 · neutral · low) · rep 1

- **Shape:** Rust axum 0.8 REST API with SQLite persistence (rusqlite, bundled).
- **Structure:** 4 source modules (main/lib/db/model), 1 test file with 6 integration tests.
- **Interfaces:** 6 HTTP routes (5 CRUD on `/books` + `/health`), 1 `books` table, `Store` CRUD library API.
- **Notable:** Validation goes beyond spec (ISBN-10/13 checksum, year range); uses `422` for validation rather than `400`; synchronous `Mutex`-guarded SQLite in async handlers; clean centralised `ApiError` → response mapping.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
