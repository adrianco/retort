# Summary: agent=hermes-local language=c model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Plain C11 REST API — hand-rolled JSON parser + threaded POSIX-socket HTTP/1.1 server, SQLite storage, no third-party deps beyond `libsqlite3`.
- **Structure:** 9 source modules (`main`, `app`, `db`, `http_server`, `json` + headers), 5 test files (4 suites + harness).
- **Interfaces:** 6 HTTP routes (5 book CRUD + `/health`), 1 SQLite table, hand-written JSON/DB/HTTP library APIs.
- **Notable:** Unusually complete for a "neutral"-prompt local-model run — clean layering (HTTP-agnostic app core is unit-testable without sockets), parameterized SQL, mutex-serialised DB access, and an end-to-end HTTP test suite over real sockets including a concurrency test.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
