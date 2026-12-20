# Summary: hermes-local · go · Muse-Glimmer-1.5-30B · q4cpp · rep 1

- **Shape:** Go stdlib `net/http` ServeMux CRUD API (Go 1.22+ method-pattern routing) with SQLite persistence via `github.com/mattn/go-sqlite3`.
- **Structure:** 1 source module (`main.go`), 1 test module (`main_test.go`), README; single `package main`.
- **Interfaces:** 7 HTTP routes (health + 5 CRUD on `/books` + list), one `books` table, a `Store` type with 6 exported-ish methods.
- **Notable:** Idiomatic standard-library-only approach — no web framework. Uses Go 1.22 `mux.HandleFunc("GET /books/{id}", …)` patterns and `r.PathValue("id")`. SQLite serialized with `SetMaxOpenConns(1)` to avoid lock contention. `DisallowUnknownFields()` for strict payload validation.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
