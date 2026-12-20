# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | MCP JSON-RPC server: tool catalog, request dispatch, stdin/stdout loop | `main()`, `serve()`, `handle()`, `catalog()` |
| data.go | CSV loading, team-name normalization, cross-file match de-duplication | `load()`, `parse()`, `key()`, `fold()`, `Graph`, `Match` |
| query.go | Query filtering + aggregation for all five tools (records, standings, stats, players) | `Query`, `Query.run()`, `Query.players()`, `Record`, `competition()`, `derby()` |
| soccer_test.go | BDD-style integration tests over real data + MCP protocol test | `TestSoccer` (10 subtests), `TestInvalidArguments` |
