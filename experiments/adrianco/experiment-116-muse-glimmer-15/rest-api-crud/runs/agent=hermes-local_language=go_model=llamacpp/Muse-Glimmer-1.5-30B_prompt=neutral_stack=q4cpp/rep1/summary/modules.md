# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | HTTP server, route handlers, SQLite store, data model | `main()`, `handler()`, `NewStore()`, `Book`, `Store` (`Create`/`List`/`Get`/`Update`/`Delete`/`Close`) |
| main_test.go | HTTP integration tests against a temp-DB server | `TestHealth`, `TestCreateAndGetBook`, `TestCreateValidation`, `TestListAndAuthorFilter`, `TestUpdateAndDelete` (10 subtests via `t.Run`) |

Build/config files (not source modules): `go.mod`, `go.sum`, `README.md`.
