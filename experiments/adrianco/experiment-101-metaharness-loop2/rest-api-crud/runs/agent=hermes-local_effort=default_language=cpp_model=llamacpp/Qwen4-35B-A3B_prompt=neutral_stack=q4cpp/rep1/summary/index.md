# Summary: agent=hermes-local model=llamacpp/Qwen4-35B-A3B stack=q4cpp prompt=neutral · rep 1

- **Shape:** C++17 REST API — Boost.Beast/Asio HTTP server over a mutex-protected SQLite store, with a self-contained hand-written JSON parser/serializer (no third-party JSON dependency).
- **Structure:** 7 source files (4 modules + headers) across src/, 4 test files (dependency-free harness) under tests/.
- **Interfaces:** 6 HTTP routes (5 CRUD + /health), one `books` SQLite table, three library classes (`BookServer`, `BookStore`, `json::Value`), one CLI entry.
- **Notable:** unusually complete for a local-model run — pimpl-hidden Beast server with clean SIGINT/SIGTERM shutdown, partial-merge PUT, id range/format checks, and 28 passing tests including concurrency, persistence-across-reopen, keep-alive reuse, and Unicode round-trip.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
