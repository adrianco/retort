# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| mcp.go | MCP JSON-RPC 2.0 server over stdio (stdlib only); tool dispatch + tool schema definitions | `main`, `serveStdio`, `(*Store).handleRequest`, `(*Store).callTool`, `toolDefs` |
| data.go | CSV loading for 6 Kaggle datasets into a unified `Match`/`Player` store; dedup; `SearchMatches` query engine | `LoadStore`, `(*Store).SearchMatches`, `Match`, `Player`, `Store`, `TeamRecord` |
| stats.go | Aggregations: team stats, head-to-head, standings, competition stats, biggest wins, best records, player search | `(*Store).TeamStats`, `(*Store).HeadToHead`, `(*Store).Standings`, `(*Store).CompetitionStats`, `(*Store).BiggestWins`, `(*Store).BestRecords`, `(*Store).SearchPlayers`, `(*Store).ListTeams`, `(*Store).ListCompetitions` |
| normalize.go | Team-name / competition normalization, accent folding, state-suffix handling, date layouts | `NormalizeTeam`, `NormalizeCompetition`, `FoldAccents`, `teamMatches` |
| ask.go | Natural-language `ask` tool: intent/entity extraction routing to the query engine | `(*Store).Ask`, `competitionFromText`, `findTeamsInText` |
| data_test.go | Fixture + real-data integration tests for loading, queries, dedup, standings, players, ask | 8 test functions |
| mcp_test.go | MCP protocol tests: initialize, tools/list, tools/call, notifications, stdio round-trip | 4 test functions |
| normalize_test.go | Team-name normalization, accent folding, date/goal parsing tests | 3 test functions |

Non-source files: `TASK.md`, `README.md`, `brazilian-soccer-mcp-guide.md`, `features/scenarios.md` (Gherkin), `data/kaggle/*.csv` (6 datasets), `go.mod`.
