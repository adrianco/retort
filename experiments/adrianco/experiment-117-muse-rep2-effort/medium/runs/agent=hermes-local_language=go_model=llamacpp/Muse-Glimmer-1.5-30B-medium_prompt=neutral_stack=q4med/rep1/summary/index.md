# Summary: go · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Go `net/http` CRUD REST API with SQLite persistence (`modernc.org/sqlite`, pure-Go), standard library only — no web framework.
- **Structure:** 3 source modules (main/handlers/store) + 1 test file.
- **Interfaces:** 6 HTTP routes (5 CRUD + `/health`); one `books` table; small `Store` + `NewHandler` library API.
- **Notable:** Uses Go 1.22+ method-pattern routing, escapes `LIKE` wildcards in the author filter, `DisallowUnknownFields` on decode, and single-connection SQLite to dodge lock errors — a notably polished, idiomatic implementation for a medium-effort local model.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
