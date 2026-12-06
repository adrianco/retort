# Summary: agent=hermes-local language=c model=mlxlocal/Qwen3.6-35B-A3B prompt=neutral stack=m35 · rep 1

- **Shape:** Raw-C REST API — hand-rolled blocking TCP/HTTP server (POSIX sockets) over SQLite, JSON via cJSON. No web framework.
- **Structure:** 2 source modules (`app.c`, `test_app.c`), 1 test file, `Makefile`, `README.md`.
- **Interfaces:** 6 HTTP routes (`/health`, `/books` GET/POST, `/books/{id}` GET/PUT/DELETE); 1 SQLite table (`books`).
- **Notable:** No HTTP library at all — request parsing, routing, and URL/query decoding are all hand-written. Single-threaded, one connection at a time, `Connection: close` per request. Tests are a socket-level integration client driven by `make test`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
