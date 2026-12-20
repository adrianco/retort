# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.c | Single-file MCP server: in-memory SQLite, CSV importer, name-normalizer, JSON-RPC stdio loop, read-only SQL query tool | `main()`, `rpc()`, `query()`, `init()`, `load()`, `key()` (SQL fn) |
| graph.sql | Derived schema run at init: `matches`/`games` tables, `records`/`standings`/`derbies` views, `rivals` seed, dedup/stage logic | tables `matches`,`games`,`rivals`; views `records`,`standings`,`derbies` |
| test.py | Integration tests driving `./soccer` over the real stdio JSON-RPC transport | 35 `assert` checks (one script) |
| Makefile | Build (`cc -std=c11 -Wall -Wextra -O2 ... -lsqlite3`) and `make test` | `soccer`, `test`, `clean` |
| SERVER.md | Operator/client docs: build, MCP client config, example SQL | — |
| README.md | Short project readme | — |
