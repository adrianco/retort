# Summary: swift · hermes-local · Qwen4-35B-A3B (q4cpp) · rep 1

- **Shape:** Pure-Swift REST API — Network.framework HTTP/1.1 server + SQLite3 persistence, zero third-party dependencies.
- **Structure:** 8 source modules (1 executable + 7 library), 4 test files (36 test functions).
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter), 1 SQLite table.
- **Notable:** Clean layering — a transport-agnostic `BookRouter` (testable without sockets), serialized `BookStore` for thread-safe DB access, and a hand-rolled framing-aware HTTP parser. Hand-written SQLite C-API bindings (including a recreated `SQLITE_TRANSIENT`) rather than a wrapper library.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
