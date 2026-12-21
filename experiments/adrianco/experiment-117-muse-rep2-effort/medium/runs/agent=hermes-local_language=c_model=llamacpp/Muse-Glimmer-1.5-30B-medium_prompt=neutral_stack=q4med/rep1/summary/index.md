# Summary: agent=hermes-local language=c model=Muse-Glimmer-1.5-30B-medium prompt=neutral stack=q4med · rep 1

- **Shape:** C REST API on raw POSIX sockets with SQLite storage and a hand-written JSON parser (no third-party HTTP/JSON libraries beyond SQLite3).
- **Structure:** 5 source modules (server.c, db.c/.h, json.c/.h) + Makefile, 1 test file (10 HTTP integration tests), README.
- **Interfaces:** 6 HTTP routes (health + full book CRUD with `?author=` filter); one `books` SQLite table.
- **Notable:** Unusually thorough for a from-scratch C stack — parameterized SQL, LIKE-wildcard escaping, chunked/Content-Length body handling, UTF-8 `\u` surrogate-pair decoding in the JSON parser, and partial-update field preservation. Serial single-connection server.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
