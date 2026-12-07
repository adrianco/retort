# Summary: swift · hermes-local · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

- **Shape:** Swift REST API with a hand-rolled POSIX-socket HTTP/1.1 server and SQLite storage — zero external dependencies.
- **Structure:** 7 source modules (2 targets: `BookAPI` executable + `BookAPIKit` library), 3 test files + 1 test helper.
- **Interfaces:** 6 HTTP routes (full CRUD + `?author=` filter + `/health`), SQLite `books` table.
- **Notable:** No third-party packages at all; thread-safe repository via a serial dispatch queue; LIKE-wildcard escaping on the author filter; `UpdateField` enum cleanly models absent-vs-null PUT fields; explicit JSON-boolean rejection for `year`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
