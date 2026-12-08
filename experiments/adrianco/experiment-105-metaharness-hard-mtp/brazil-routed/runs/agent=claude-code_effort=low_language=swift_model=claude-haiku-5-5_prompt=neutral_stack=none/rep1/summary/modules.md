# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BrazilianSoccerMCP/main.swift | Executable entry point: load CSVs, serve MCP over stdio (one JSON message per line) | top-level `main` |
| Sources/SoccerCore/MCPServer.swift | JSON-RPC 2.0 / MCP server: `initialize`, `ping`, `tools/list`, `tools/call` | `MCPServer`, `process(line:)`, `handle(_:)` |
| Sources/SoccerCore/ToolCatalog.swift | The 8 MCP tool definitions (schemas + handlers) and text formatting | `ToolCatalog.all`, `Format` |
| Sources/SoccerCore/ToolSupport.swift | Tool arg parsing/validation (`ToolArguments`), `ToolSpec`, schema helpers | `ToolSpec`, `ToolArguments`, `ToolError` |
| Sources/SoccerCore/SoccerDatabase.swift | In-memory store holding matches + players | `SoccerDatabase` |
| Sources/SoccerCore/MatchQueries.swift | Match filtering, team records, rankings, standings, head-to-head, league stats | `findMatches`, `teamRecords`, `rankTeams`, `standings`, `headToHead`, `leagueStatistics` |
| Sources/SoccerCore/PlayerQueries.swift | Player search + Brazilian-club squad aggregation | `findPlayers`, `brazilianPlayersByClub` |
| Sources/SoccerCore/DataLoader.swift | Loads the six Kaggle CSVs into a database with de-duplication | `DataLoader.load(from:)` |
| Sources/SoccerCore/CSV.swift | RFC-4180-ish CSV parser (quotes, CRLF, BOM) | `CSV` parser |
| Sources/SoccerCore/Models.swift | Domain types: `Match`, `Player`, `TeamRecord`, filters, metrics | `Match`, `Player`, `TeamRecord`, `MatchFilter`, `PlayerFilter`, `RankMetric` |
| Sources/SoccerCore/TeamIdentity.swift | Team-name normalization (suffixes, states, renames) | `TeamIdentity` |
| Sources/SoccerCore/TextFold.swift | Accent/case folding for name matching | `TextFold` |
| Sources/SoccerCore/JSONValue.swift | Codable dynamic JSON value for JSON-RPC payloads | `JSONValue` |
| Tests/SoccerCoreTests/QueryTests.swift | Match/team/player query behavior | 16 test functions |
| Tests/SoccerCoreTests/ParsingTests.swift | CSV parsing, date parsing, team-identity normalization | 18 test functions |
| Tests/SoccerCoreTests/MCPServerTests.swift | MCP protocol: initialize, tools/list, tools/call, error paths | 11 test functions |
| Tests/SoccerCoreTests/DataLoaderTests.swift | Multi-source loading, de-duplication, real-dataset load | 7 test functions |
| Tests/SoccerCoreTests/TestSupport.swift | Shared fixtures/helpers for tests | (helpers) |
