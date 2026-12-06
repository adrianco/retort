# Summary: hermes-local · objc · llamacpp/Qwen4-35B-A3B · neutral · q4cpp · rep 1

- **Shape:** Pure Objective-C REST API — hand-rolled HTTP/1.1 server on BSD sockets + GCD, SQLite persistence via the `sqlite3` C API, JSON via `NSJSONSerialization`. Zero external dependencies (Foundation + system libsqlite3 only).
- **Structure:** 5 source modules (Book, BookStore, BookAPI, HTTPServer, main) + 1 test file; ~1890 LOC incl. tests.
- **Interfaces:** 6 HTTP routes (health + full CRUD) with a `?author=` filter, 1 CLI with 3 flags, one `books` SQLite table.
- **Notable:** Clean three-layer separation (store / router / socket) lets the router be unit-tested in-process while integration tests drive a real socket on an ephemeral port. Parameterized SQL, serialized DB access for thread safety, 405+`Allow` and 201+`Location` semantics — well beyond the task's minimum.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
