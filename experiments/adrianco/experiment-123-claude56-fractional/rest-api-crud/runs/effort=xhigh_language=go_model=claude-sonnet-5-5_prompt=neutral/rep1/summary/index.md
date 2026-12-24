# Summary: effort=xhigh language=go model=claude-sonnet-5-5 prompt=neutral · rep 1

- **Shape:** Go `net/http` CRUD REST API backed by SQLite (pure-Go `modernc.org/sqlite`), standard-library only.
- **Structure:** 4 source modules (main, handlers, store, book) + 2 test files.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter); 1 SQLite table; no CLI.
- **Notable:** No web framework — uses Go 1.22+ method/path routing; strict JSON decoding with body-size cap; recover + logging middleware; graceful shutdown; validation aggregates all field problems; 15 test functions (many table-driven) including concurrency and persistence-across-reopen.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
