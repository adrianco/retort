# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Dependency-free stdio JSON-RPC MCP server over the Kaggle CSVs: CSV loader, query engine, and tool dispatch | `main()`, `LoadDatabase()`, `SearchMatches()`, `TeamStats()`, `HeadToHead()`, `SearchPlayers()`, `Standings()`, `call()`, `toolDefs()` |
| main_test.go | Query-capability tests exercising load, match search, player search, team stats, standings, and name normalization | `TestNormalization`, `TestDatabaseQueries`, `TestDateRange` |
| go.mod | Module definition (`brazilian-soccer-mcp`, go 1.27), no external deps | — |
| data/kaggle/*.csv | Six provided source datasets (5 match files + FIFA players) | — |
| README.md | Usage notes | — |
