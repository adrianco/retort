# Summary: effort=xhigh language=python model=claude-sonnet-5-6 prompt=neutral · rep 1

- **Shape:** Standard-library-only WSGI REST API (`wsgiref` + `sqlite3`), zero runtime dependencies.
- **Structure:** 4 source modules (app / db / validation / server) + 1 test file.
- **Interfaces:** 6 HTTP routes (5 CRUD + health), 1 WSGI entry point, CLI with host/port/db flags.
- **Notable:** No web framework at all — raw WSGI routing. Thread-safe connection-per-operation store, Unicode-aware case-insensitive author filter via a registered SQL function, surrogate-rejection validation, body-size cap, and a real over-HTTP lifecycle test alongside `wsgiref.validate`-wrapped in-process tests.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
