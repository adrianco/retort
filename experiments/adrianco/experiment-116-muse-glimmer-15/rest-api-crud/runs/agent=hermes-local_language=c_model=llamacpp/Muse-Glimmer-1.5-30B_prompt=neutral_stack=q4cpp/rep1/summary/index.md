# Summary: agent=hermes-local language=c model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** C REST API using raw BSD sockets for HTTP/1.1, SQLite for storage, and cJSON for JSON — no web framework.
- **Structure:** 3 C source/header files (main.c, db.c, db.h) + Makefile + README; 1 test file.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); 8 `db_*` library functions; one `books` table.
- **Notable:** Hand-written HTTP parser (Content-Length, `Expect: 100-continue`, URL-decoding of query values); parameterized SQL throughout; validation exceeds spec (type-checks and rejects fractional years). Single-threaded, one-request-per-connection server.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
