# Summary: objc · llamacpp/Qwen4-35B-A3B · q4cpp · neutral · rep 1

- **Shape:** Objective-C REST API — hand-rolled BSD-socket HTTP/1.1 server + SQLite (libsqlite3), zero third-party deps, Foundation + ARC.
- **Structure:** 5 source modules (+4 headers) and 1 standalone test file.
- **Interfaces:** 6 HTTP routes (health + 5 CRUD), 1 CLI binary, 1 `books` SQLite table.
- **Notable:** No framework used at all — the model wrote its own HTTP/1.1 server and SQLite bindings. DB access serialized via a private dispatch queue. Tests are a dependency-free runner that spins up a live server on an ephemeral port and exercises every endpoint via NSURLSession (79 checks, 0 failures).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
