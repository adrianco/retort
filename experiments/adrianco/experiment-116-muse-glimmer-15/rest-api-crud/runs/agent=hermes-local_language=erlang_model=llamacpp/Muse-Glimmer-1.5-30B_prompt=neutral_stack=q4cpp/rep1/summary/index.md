# Summary: erlang · hermes-local · Muse-Glimmer-1.5-30B · q4cpp · rep 1

- **Shape:** Erlang/OTP REST API — Cowboy HTTP router + handlers, Mnesia (disc_copies) embedded persistence, OTP built-in `json` module.
- **Structure:** 6 source modules + app resource file, 1 test file (8 EUnit HTTP integration tests).
- **Interfaces:** 6 HTTP routes (full CRUD + `?author=` filter + `/health`); `books_store` CRUD library API over an Mnesia `book` table.
- **Notable:** Idiomatic OTP app/supervisor/gen_server layering; chooses Mnesia as the "embedded DB equivalent" of SQLite with real disk persistence verified across an app restart; ASCII-only case folding written explicitly to avoid UTF-8 corruption; `rebar.config` builds with `warnings_as_errors`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
