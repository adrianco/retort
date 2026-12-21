# Summary: clojure · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Clojure REST API — Compojure + Ring/Jetty with SQLite persistence via `clojure.java.jdbc`.
- **Structure:** 3 source modules (core / handlers / db), 2 test files (6 integration tests).
- **Interfaces:** 6 HTTP routes + a catch-all 404; one `books` SQLite table.
- **Notable:** Clean 3-layer separation; transactional insert; `?author=` filter escapes LIKE wildcards; env-var config (`PORT`/`BOOKS_DB`); `Location` header and malformed-JSON-as-400 beyond the spec.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
