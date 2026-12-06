# Summary: clojure · hermes-local · Qwen3.6-35B-A3B · prompt=neutral · stack=m35 · rep 1

- **Shape:** Clojure Ring/Jetty REST API with SQLite persistence via clojure.java.jdbc.
- **Structure:** 2 source modules (core, db), 1 test file (8 tests), project.clj + README.
- **Interfaces:** 7 HTTP routes (full CRUD + `?author=` filter + `/health`); one `books` table.
- **Notable:** Hand-rolled `cond` router instead of Compojure (which is declared as a
  dependency but unused); DB handle injected into `make-app` for testable integration
  tests; no error handling around DB exceptions (duplicate ISBN / bad update keys → 500).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
