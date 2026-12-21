# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| mcp.go | Stdio JSON-RPC 2.0 MCP server: request routing, tool definitions, `main` | `main`, `ServeStdio`, `(*Store).handle`, `(*Store).toolDefs`, `(*Store).callTool` |
| load.go | CSV reader + `Match`/`Player`/`Store` types, date/goal parsing, `LoadStore` | `LoadStore`, `Match`, `Player`, `Store`, `readCSV`, `parseDate` |
| loaders.go | Per-file CSV adapters for the 6 Kaggle datasets | `loadBrasileirao`, `loadBrazilianCup`, `loadLibertadores`, `loadBRFootball`, `loadNovoBrasileiro`, `loadFIFA` |
| queries.go | Query/aggregation engine over the loaded store | `SearchMatches`, `TeamStats`, `HeadToHead`, `Standings`, `DatasetStats`, `BiggestWins`, `SearchPlayers`, `TeamCompetitions`, `BestHomeRecord` |
| normalize.go | Team-name / text normalization and competition canonicalization | `NormalizeTeam`, `NormalizeText`, `CanonicalCompetition`, `CompetitionMatches` |
| ask.go | Natural-language `ask` tool: intent extraction + dispatch to queries | `(*Store).Ask`, `findYear`, `findTeams`, `findCompetition` |
| format.go | Human-readable text rendering of query results | `formatMatches`, `formatTeamStats`, `formatStandings`, `formatPlayers`, `formatDatasetStats` |
| server_test.go | Fixture-based unit tests for loading, queries, MCP protocol | 9 test functions |
| realdata_test.go | Real-data integration test asserting per-file counts + cross-file queries | `TestRealData`, `mustJSON` |
| go.mod | Module declaration (`brazilsoccer`, go 1.23), stdlib-only, no dependencies | — |
