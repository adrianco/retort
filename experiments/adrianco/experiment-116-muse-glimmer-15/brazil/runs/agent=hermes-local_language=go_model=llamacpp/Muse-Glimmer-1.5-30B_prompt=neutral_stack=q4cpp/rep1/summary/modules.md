# Modules

Stdlib-only Go program (`module brazilian-soccer-mcp`, go 1.27). No external dependencies.

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | CLI entry: parse `-data`/`-version`, load store, serve MCP over stdio | `main()` |
| mcp.go | MCP JSON-RPC 2.0 server over newline-delimited stdio; dispatch, tool registry | `MCPServer`, `Handle`, `Serve`, `dispatch`, `callTool`, `toolDefs` |
| store.go | In-memory data model + CSV loaders for all six datasets + cross-file dedup | `Store`, `Match`, `Player`, `Load`, `Summary` |
| query.go | Typed query/aggregation methods over the store | `SearchMatches`, `HeadToHead`, `TeamStats`, `Standings`, `TopScoringTeams`, `BiggestWins`, `CompetitionStats`, `BestRecord`, `Derbies`, `CompetitionsFor`, `SearchPlayers`, `BrazilianPlayersByClub` |
| normalize.go | Team-name/competition normalization, date and int parsing | `NormalizeString`, `NormalizeTeam`, `TeamMatches`, `ParseDate`, `ParseInt`, `CompetitionGroup`, `CompetitionMatches`, `CanonicalCompetition` |
| natural.go | Heuristic natural-language front end routing a question to a typed query | `AnswerQuestion`, `detectTeams`, `detectCompetition`, `FindYear` |
| format.go | Human-readable text formatting of query results for tool output | `FormatMatches`, `FormatHeadToHead`, `FormatTeamStats`, `FormatStandings`, `FormatBiggestWins`, `FormatCompetitionStats`, `FormatBestRecord`, `FormatPlayers` |
| store_test.go | Fixture-based unit tests for loaders and every query | 11 test functions |
| mcp_test.go | MCP protocol tests + real-data integration test | 4 test functions |
