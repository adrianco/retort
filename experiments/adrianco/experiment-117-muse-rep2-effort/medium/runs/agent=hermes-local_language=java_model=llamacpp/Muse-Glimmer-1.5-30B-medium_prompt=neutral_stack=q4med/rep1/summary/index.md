# Summary: java · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Java 21 REST CRUD on the JDK built-in `HttpServer` (no web framework), Jackson for JSON, SQLite via Xerial `sqlite-jdbc`.
- **Structure:** 4 main modules + 2 test files; clean HTTP/persistence separation (`BookApiServer` ↔ `BookStore`).
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter); `books` SQLite table; `BookStore` library API.
- **Notable:** Parameterized SQL throughout; LIKE-wildcard escaping in the author filter; NULL-safe `year` mapping; tests run against a live server on an ephemeral port and verify on-disk persistence across reopen.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
