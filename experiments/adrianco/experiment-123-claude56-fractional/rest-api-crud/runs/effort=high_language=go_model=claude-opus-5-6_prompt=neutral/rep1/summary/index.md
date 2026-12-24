# Summary: effort=high_language=go_model=claude-opus-5-6_prompt=neutral · rep 1

- **Shape:** Go `net/http` (Go 1.22+ method+pattern routing) CRUD REST API over SQLite via pure-Go `modernc.org/sqlite`.
- **Structure:** 3 source modules (main/api/store) + 1 test file, 442 source LOC / 299 test LOC.
- **Interfaces:** 6 HTTP routes (5 book CRUD + health), parameterized SQL, WAL-mode persistent store.
- **Notable:** Production-grade for the task — graceful shutdown, server timeouts, request body size cap, strict JSON decoding (rejects trailing data/wrong types), structured field-level validation errors, SQL-injection test, concurrency test, persistence-across-reopen test, and opaque 500s that don't leak internals.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
