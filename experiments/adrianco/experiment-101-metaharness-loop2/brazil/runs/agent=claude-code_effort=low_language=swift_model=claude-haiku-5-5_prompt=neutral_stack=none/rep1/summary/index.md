# Codebase Summary — Brazilian Soccer MCP Server (Swift)

A Swift Package Manager project implementing an MCP (Model Context Protocol) server
over stdio JSON-RPC 2.0 that answers natural-language questions about Brazilian
soccer from the pre-downloaded Kaggle CSVs.

## Modules

| Module | File | Role |
|--------|------|------|
| Entry point | `Sources/BrazilianSoccerMCP/main.swift` (32) | Loads the dataset, serves newline-delimited JSON-RPC over stdin/stdout |
| Protocol | `Sources/SoccerCore/MCPServer.swift` (110) | JSON-RPC 2.0 dispatcher: `initialize`, `ping`, `tools/list`, `tools/call`; notifications unanswered |
| Tools | `Sources/SoccerCore/SoccerTools.swift` (309) | 8 MCP tools + typed argument validation (`ToolArguments`, `ToolError`) |
| Queries | `Sources/SoccerCore/SoccerDatabase.swift` (206) | In-memory store; match/team/head-to-head/standings/summary/player queries |
| Models | `Sources/SoccerCore/Models.swift` (157) | `Match`, `Player`, `TeamKey`, `MatchFilter`, `TeamTally`, `Competition`, `Venue` |
| Normalization | `Sources/SoccerCore/Normalization.swift` (188) | Team-name folding, state suffixes, date parsing (ISO + DD/MM/YYYY), position groups |
| Ingestion | `Sources/SoccerCore/DataLoader.swift` (141) | Reads all 6 CSVs, deduplicates cross-source matches within a 3-day window |
| CSV | `Sources/SoccerCore/CSVReader.swift` (70) | Quote-aware CSV record parser |

## Tool surface (8 tools)

`search_matches`, `team_record`, `head_to_head`, `league_standings`,
`league_summary`, `search_players`, `brazilian_clubs_summary`, `dataset_info`.

## Data flow

`main.swift` → `SoccerDatabase.load(from: data/kaggle)` → `DataLoader` parses the 6
CSVs via `CSVReader`, normalizing names/dates → queries run as linear scans over the
in-memory arrays (~15k matches, 18,207 players) → `SoccerTools` handlers format text
responses returned through `MCPServer`.

## Tests

70 XCTest cases across 7 files (CSVReader, DataLoader, Normalization, MCPServer,
SoccerDatabase, RealData, Fixtures). `RealDataTests` runs against the actual Kaggle
files (asserts 18,207 players, load < 5s) and is guarded by `XCTSkipUnless` so it is
skipped only when the data directory is absent — present here, so it executed.

## Notable qualities

- No external dependencies; pure Foundation + Swift PM.
- Boundary validation on every tool argument with LLM-readable error messages.
- Cross-source match de-duplication (richest file wins) handling state-suffix and
  date-format variation across the five match files.
