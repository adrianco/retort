# Summary: hermes-local · go · Qwen4-35B-A3B-4bit · neutral · q4-rec · rep 1

- **Shape:** Go `net/http` CRUD REST API over SQLite (`modernc.org/sqlite`, pure-Go driver), hand-rolled router, no web framework.
- **Structure:** 3 source modules (`main.go`, `api.go`, `store.go`), 2 test files (`api_test.go`, `store_test.go`).
- **Interfaces:** 7 HTTP routes (root, health, books CRUD + author filter); exported `Store` with 5 methods; `Book` data type.
- **Notable:** Clean layering (HTTP handlers vs. storage), request-body size cap (1 MiB), `SetMaxOpenConns(1)` to serialise SQLite writes, case-insensitive author filter, 405 with `Allow` header on method mismatch. A root `/` route was added after the harness readiness probe (polls `/` on `:8000`) failed the first attempt.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
