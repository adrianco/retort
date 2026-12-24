# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/index.ts | CLI/stdio entrypoint — starts the MCP server | `startServer()` call |
| src/server.ts | MCP JSON-RPC 2.0 over stdio; 18 tool definitions + dispatch | `TOOLS`, `callTool()`, `handleMessage()`, `startServer()` |
| src/data.ts | In-memory data store; loads 6 CSVs; all query/aggregation logic | `SoccerData`, `canonicalCompetition()`, `DERBIES` |
| src/query.ts | Deterministic natural-language router over `SoccerData` | `answerQuestion()` |
| src/normalize.ts | RFC-4180 CSV parser, team-name normalization, date parsing | `parseCsv()`, `normalizeTeamName()`, `parseDate()`, `stripAccents()`, `teamMatches()` |
| src/format.ts | Text formatters + MCP result envelopes | `fmtMatch()`, `fmtPlayer()`, `fmtStats()`, `fmtStanding()`, `textResult()`, `errorResult()` |
| src/types.ts | Shared types | `Match`, `Player`, `TeamStats`, `StandingRow`, `MatchQuery`, `SourceId` |
| test/soccer.test.ts | node:test suite | 15 test functions |
