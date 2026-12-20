# Summary: agent=codex effort=low language=objc model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Single-file Objective-C (ARC) HTTP server on a raw BSD socket, using CFNetwork's `CFHTTPMessage` for request parsing and SQLite (`libsqlite3`) for persistence.
- **Structure:** 1 source module (`main.m`, 173 LOC), 1 test file (`test_books.py`, 4 integration tests), plus `Makefile` and `README.md`.
- **Interfaces:** 6 HTTP routes (`/health`, `/books` ×2 verbs, `/books/{id}` ×3 verbs); one SQLite table `books`.
- **Notable:** Unusually compact — the entire CRUD server, validation, HTTP framing and DB access fit in ~173 lines using `INSERT/UPDATE/DELETE ... RETURNING *`. Adds a `--socket-stdin` single-request mode purpose-built so the Python tests can drive it over a Unix socketpair without opening a TCP port.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
