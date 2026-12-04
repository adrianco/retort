# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/SoccerCore/Models.swift | Domain models for matches and players | `Match`, `Player`, `MatchResult` |
| Sources/SoccerCore/TextNormalizer.swift | Team-name/date/accent normalisation and team identity | `TeamRef`, `TextNormalizer.fold`, `.team`, `.isoDay` |
| Sources/SoccerCore/CSVParser.swift | RFC 4180 CSV parsing (quotes, CRLF, BOM) | `CSVRecord`, `CSVParser.parseRows`, `.parseRecords` |
| Sources/SoccerCore/DataLoader.swift | Loads the six Kaggle CSVs into models, dedupes | `DataSet`, `DataLoader.load` |
| Sources/SoccerCore/SoccerDatabase.swift | In-memory query engine over matches/players | `SoccerDatabase`, `MatchFilter`, `PlayerFilter`, `TeamRecord`, `StandingRow`, `LeagueStats` |
| Sources/SoccerMCPServer/JSONRPC.swift | JSON-RPC 2.0 request/response helpers | `JSONRPC`, `JSONRPCError`, `JSONRPCErrorCode` |
| Sources/SoccerMCPServer/ToolArguments.swift | Tool-call argument validation at the MCP boundary | `ToolArguments`, `ToolError` |
| Sources/SoccerMCPServer/ToolRegistry.swift | Defines the 7 MCP tools and their handlers | `ToolRegistry`, `ToolDefinition` |
| Sources/SoccerMCPServer/MCPServer.swift | MCP lifecycle + tools/list + tools/call dispatch | `MCPServer`, `.handle(line:)` |
| Sources/SoccerMCPServer/Formatting.swift | Renders query results as plain text answers | `Formatting.matchList`, `.teamRecord`, `.standings`, `.leagueStats`, `.players` |
| Sources/SoccerMCP/main.swift | Executable: load data, serve MCP over stdio | top-level `main` |
| Tests/SoccerCoreTests/CSVParserTests.swift | CSV parser unit tests | 4 test functions |
| Tests/SoccerCoreTests/TextNormalizerTests.swift | Name/date normalisation tests | 9 test functions |
| Tests/SoccerCoreTests/DataLoaderTests.swift | Loader + dedupe + skip-count tests (fixtures) | 7 test functions |
| Tests/SoccerCoreTests/SoccerDatabaseTests.swift | Query-engine tests (records, standings, stats) | 13 test functions |
| Tests/SoccerCoreTests/RealDatasetTests.swift | Integration tests against real data/kaggle CSVs | 5 test functions (guarded by `XCTSkipUnless`) |
| Tests/SoccerCoreTests/TestFixtures.swift | Shared fixture builders | (helpers) |
| Tests/SoccerMCPServerTests/MCPServerTests.swift | JSON-RPC lifecycle + tool-call tests | 20 test functions |
| Tests/SoccerMCPServerTests/TestFixtures.swift | Shared fixture builders | (helpers) |
