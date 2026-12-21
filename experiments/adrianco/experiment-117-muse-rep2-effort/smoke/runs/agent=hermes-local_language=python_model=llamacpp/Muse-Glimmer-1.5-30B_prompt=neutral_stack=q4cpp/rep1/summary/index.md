# Summary: hermes-local · python · llamacpp/Muse-Glimmer-1.5-30B · q4cpp · rep 1

- **Shape:** Pure-stdlib Python REST API — `http.server.ThreadingHTTPServer` + `sqlite3`, no third-party dependencies.
- **Structure:** 1 source module (`app.py`), 1 test module (`test_app.py`, 7 tests), README + requirements.
- **Interfaces:** 7 HTTP routes (health, 5 CRUD, PATCH→405), `BookStore` library API, 1 SQLite table.
- **Notable:** Thread-safe store with an `RLock`; validation beyond spec (typed `year` range, non-empty `isbn`); 405 on PATCH; a dedicated SQLite-persistence-across-restart test. No external framework at all.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
