# Summary: swift · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

- **Shape:** Zero-dependency Swift REST API — hand-rolled HTTP/1.1 server on raw POSIX sockets, SQLite persistence via the SDK `SQLite3` module.
- **Structure:** 4 source modules, 2 test files (17 tests total).
- **Interfaces:** 6 HTTP routes (full CRUD + `?author=` filter + `/health`), 1 SQLite table, small library API, 1 CLI invocation form.
- **Notable:** No external packages — builds offline. Production-grade server details (IPv6 dual-stack with IPv4 fallback, poll-based accept loop with bounded `stop()`, SIGPIPE ignored, socket timeouts, 1 MiB body / 64 KiB header caps, percent-decoded query parsing). PUT uses merge semantics with JSON-null clearing.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
