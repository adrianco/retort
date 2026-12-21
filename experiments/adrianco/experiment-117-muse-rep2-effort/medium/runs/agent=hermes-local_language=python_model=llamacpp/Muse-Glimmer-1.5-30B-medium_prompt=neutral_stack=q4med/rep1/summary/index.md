# Summary: hermes-local · python · Muse-Glimmer-1.5-30B-medium · q4med · neutral · rep 1

- **Shape:** Flask REST API with stdlib `sqlite3` persistence, app-factory pattern.
- **Structure:** 1 source module (`app.py`), 1 test file (`test_app.py`, 8 tests), README + requirements.
- **Interfaces:** 6 HTTP routes (health + 5 CRUD), 1 `books` SQLite table, `create_app(db_path)` factory.
- **Notable:** Shared validation across POST/PUT with merged-record checking for partial updates; per-request connections (no pooling); case-insensitive substring author filter; JSON error handlers for 400/404/405.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
