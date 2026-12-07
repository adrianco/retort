# Summary: objc · llamacpp/Qwen4-35B-A3B · q4cpp · neutral · rep 1

- **Shape:** Objective-C REST API — hand-rolled BSD-socket HTTP/1.1 server, SQLite (libsqlite3) storage, Foundation JSON, zero third-party dependencies.
- **Structure:** 7 source files (3 `.m`/`.h` module pairs + `main.m`), 1 test file (5 suites, 85 checks).
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter); `BookStore`/`BookAPI`/`HTTPServer` exported classes.
- **Notable:** cleanly layered (server ↔ handler protocol ↔ store), thread-safe store via `NSLock`, ephemeral-port integration tests over real TCP, graceful SIGINT/SIGTERM shutdown — well beyond a minimal CRUD stub.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
