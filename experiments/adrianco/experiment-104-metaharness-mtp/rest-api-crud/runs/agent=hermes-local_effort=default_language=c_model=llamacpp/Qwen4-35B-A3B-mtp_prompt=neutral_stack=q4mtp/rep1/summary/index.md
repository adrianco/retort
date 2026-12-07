# Summary: c · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

- **Shape:** Plain-C REST API — hand-rolled HTTP/1.1 server over POSIX sockets + in-tree JSON parser, SQLite persistence (only external dep: `libsqlite3`).
- **Structure:** 9 source files (5 `.c` + 4 `.h`), 2 test files (C unit + shell integration).
- **Interfaces:** 6 HTTP routes (health + full CRUD with `?author=` filter), 1 CLI binary, `books` SQLite table.
- **Notable:** Routing/validation core is transport-independent (unit-testable without sockets); full input validation and correct HTTP status codes (201/200/204/400/404/405 + `Allow`); self-reports ASan/UBSan-clean and zero compiler warnings.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
