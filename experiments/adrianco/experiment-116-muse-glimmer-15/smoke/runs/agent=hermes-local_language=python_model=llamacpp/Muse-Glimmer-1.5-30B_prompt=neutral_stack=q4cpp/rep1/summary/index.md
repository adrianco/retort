# Summary: hermes-local · python · Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

- **Shape:** Flask REST API with a raw-`sqlite3` book store (no ORM).
- **Structure:** 1 source module + 1 test module (11 test functions).
- **Interfaces:** 6 HTTP routes (5 CRUD + `/health`), 1 SQLite table, `create_app()` factory + `BookStore` class.
- **Notable:** Thread-safe store via `RLock`; strict validation (bool rejected as `year`); case-insensitive author filter; `create_app(db_path)` factory enables per-test temp DBs. Clean, idiomatic single-file implementation.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
