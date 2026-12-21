# Summary: objc · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Objective-C REST API — Foundation + raw POSIX sockets HTTP/1.1 server with SQLite (C API) persistence, zero third-party dependencies.
- **Structure:** 3 source modules (main/BookAPI/BookStore) + 2 test files (unit + integration), Makefile, README.
- **Interfaces:** 6 HTTP routes (5 CRUD on /books + /health); SQLite `books` table.
- **Notable:** Clean separation of socket I/O (main.m) from routing/validation (BookAPI) so the handler is unit-testable without a live server; prepared statements and lock-serialized DB access; thorough validation (integer-year check rejects bool/float/string, explicit-null clears on PUT).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
