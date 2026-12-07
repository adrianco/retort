# Summary: clojure · llamacpp/Qwen4-35B-A3B-mtp · prompt=neutral · rep 1

- **Shape:** Clojure REST API — Compojure routes + Ring/Jetty, SQLite via clojure.java.jdbc, Cheshire JSON.
- **Structure:** 3 source modules (core/handlers/db), 2 test files (296 src LOC, 205 test LOC).
- **Interfaces:** 7 HTTP routes (6 CRUD + health, plus catch-all 404); one `books` SQLite table.
- **Notable:** Clean layering (wiring / handlers / storage); transactional insert for correct `last_insert_rowid()`; LIKE-wildcard escaping on the author filter; JSON 400/404/500 error handling throughout; 8 integration tests against a fresh temp DB per test.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
