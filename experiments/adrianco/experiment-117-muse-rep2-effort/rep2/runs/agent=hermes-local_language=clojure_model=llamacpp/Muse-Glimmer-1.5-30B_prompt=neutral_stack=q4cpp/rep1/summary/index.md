# Summary: clojure · Muse-Glimmer-1.5-30B / hermes-local / q4cpp · rep 1

- **Shape:** Compojure + Ring/Jetty REST API with SQLite persistence (clojure.java.jdbc).
- **Structure:** 3 source modules (core / handlers / db), 2 test files.
- **Interfaces:** 6 HTTP routes (health + 5 CRUD) plus a catch-all 404; one `books` SQLite table.
- **Notable:** Clean separation of concerns (middleware-based body parsing and exception handling), SQL `LIKE` escaping for the author filter, typed-field validation, and transactional inserts — more thorough than the spec's minimum.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
