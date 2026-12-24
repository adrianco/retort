# Summary: effort=low language=go model=claude-opus-5-6 prompt=neutral · rep 1

- **Shape:** Go `net/http` CRUD REST API with SQLite persistence (`modernc.org/sqlite`, pure Go), standard-library routing only — no web framework.
- **Structure:** 3 source modules + 1 test file (626 LOC total), README.
- **Interfaces:** 6 HTTP routes (5 CRUD + health), 1 `books` table, a small `Store` library API.
- **Notable:** uses Go 1.22+ method-aware mux patterns (`GET /books/{id}`), graceful shutdown with signal handling, defensive JSON decoding (body-size cap, trailing-data and type rejection), and JSON 404/405 fallbacks.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
