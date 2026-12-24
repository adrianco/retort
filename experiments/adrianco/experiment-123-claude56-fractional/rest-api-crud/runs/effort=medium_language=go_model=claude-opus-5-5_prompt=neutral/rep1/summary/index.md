# Summary: effort=medium_language=go_model=claude-opus-5-5_prompt=neutral · rep 1

- **Shape:** Go `net/http` (1.22+ pattern mux) CRUD REST API backed by SQLite via the pure-Go `modernc.org/sqlite` driver (no CGO).
- **Structure:** 3 source modules (main/handlers/store) + 1 test file.
- **Interfaces:** 6 HTTP routes (health + 5 CRUD), 1 `books` table, ~8 exported library symbols.
- **Notable:** Clean separation of transport (handlers) from persistence (store); thorough input hygiene (body size cap, `DisallowUnknownFields`, single-JSON-object enforcement, ISBN-10/13 checksum-less format validation); case-insensitive author filter.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
