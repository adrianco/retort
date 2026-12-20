# Summary: Muse-Glimmer-1.5-30B python/hermes-local q4cpp (neutral) · rep 1

- **Shape:** Python stdlib-only REST API — `http.server.ThreadingHTTPServer` + `sqlite3`, zero third-party dependencies.
- **Structure:** 1 source module (`app.py`), 1 test file (`tests/test_api.py`, 18 cases), README, requirements.txt.
- **Interfaces:** 6 documented HTTP routes (full CRUD + `/health`), plus 405 handling for unsupported methods on known paths; `BookStore` library API persisting to SQLite.
- **Notable:** Unusually disciplined for a 30B local model — thread-safe store with a deliberate `RLock` (fixed from an observed deadlock), explicit `bool`-is-int rejection in validation, case-insensitive author filter, and trailing-slash normalization.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
