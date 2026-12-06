# Summary: hermes-local · go · llamacpp/Qwen4-35B-A3B · prompt=neutral · stack=q4cpp · rep 1

- **Shape:** Go `net/http` (1.22+ routing) CRUD service with a real SQLite backend via the pure-Go `modernc.org/sqlite` driver (no cgo).
- **Structure:** 4 source modules + 2 test files; clean handler/store/model separation.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); 3-method store API; one `books` table.
- **Notable:** Idiomatic standard-library design — graceful shutdown, parameterized SQL, sentinel-error-to-HTTP mapping, `Location` header on create, `405` on wrong method. Tests cover both the store and the HTTP layer (10 test functions, 11 subtests, 0 skips).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
