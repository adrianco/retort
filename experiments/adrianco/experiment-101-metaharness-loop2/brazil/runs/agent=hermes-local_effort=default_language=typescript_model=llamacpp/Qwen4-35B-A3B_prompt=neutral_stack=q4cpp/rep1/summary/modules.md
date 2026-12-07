# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/types.ts | Shared domain types (unified Match/Player/stats shapes) | `Match`, `Player`, `MatchStats`, `HeadToHead`, `StandingRow`, `Competition` |
| src/csv.ts | Dependency-free CSV parser (quotes, BOM, CRLF, embedded newlines) | `parseCsv`, `loadCsv`, `rowToObject`, `toInt`, `toFloat` |
| src/normalize.ts | Team-name/date normalization + fuzzy team matching | `normalizeTeamName`, `teamMatches`, `normalizeDate`, `normalizeTime`, `stripAccents` |
| src/store.ts | Loads 6 CSVs into unified records; builds team/competition/season indexes; dedups overlapping fixtures | `DataStore`, `getMatchesForTeam()`, `listKnownTeams()` |
| src/query.ts | Read-side query engine for all 5 capability categories | `QueryEngine`, `findMatches`, `headToHead`, `teamStats`, `findPlayers`, `standings`, `leagueAverages`, `biggestWins` |
| src/server.ts | MCP server wiring 15 tools (zod schemas) over the engine | `createServer()` |
| src/index.ts | stdio entry point: load data, serve MCP | `main()` |
| tests/fixtures.ts | Shared singleton DataStore/QueryEngine for the suite | `getEngine()`, `getStore()`, `DATA_DIR` |
| tests/units.test.ts | CSV parsing, team-name & date normalization units | 14 tests |
| tests/query.test.ts | Query-engine scenarios across all capabilities | 30 tests |
| tests/mcp.test.ts | MCP protocol integration + performance budgets | 10 tests |
