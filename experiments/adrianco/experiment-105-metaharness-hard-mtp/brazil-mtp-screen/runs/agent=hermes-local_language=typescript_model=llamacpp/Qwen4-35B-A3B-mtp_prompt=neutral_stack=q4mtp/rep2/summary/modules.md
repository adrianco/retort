# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/csv.ts | Streaming/robust CSV parser (quotes, embedded commas) into row records | `parseCsvTable()` |
| src/normalize.ts | Team-name/date/number normalization, state-abbrev stripping, aliases | `normalizeTeamName`, `foldText`, `displayTeamName`, `parseDate`, `parseSeason`, `parseIntOrNull` |
| src/types.ts | Shared type definitions for matches, players, records, filters | `MatchRecord`, `PlayerRecord`, `StandingRow`, `HeadToHead`, `CompetitionId`, `RecordSummary` |
| src/datastore.ts | Loads 6 Kaggle CSVs, de-dupes/merges matches, builds query indexes | `loadDataStore()`, `datasetInfo()`, `COMPETITION_NAMES`, `DataStore` |
| src/queries.ts | Pure query engine over the DataStore knowledge graph | `searchMatches`, `headToHead`, `teamStats`, `standings`, `teamRankings`, `leagueStats`, `biggestWins`, `searchPlayers`, `clubPlayerSummary`, `venueRecords`, `derbyMatches`, `competitionsForTeam` |
| src/format.ts | Human-readable text formatting of query results + competition resolution | `formatMatchList`, `formatHeadToHead`, `formatStandings`, `formatPlayerSearch`, `resolveCompetition`, … |
| src/nlrouter.ts | Natural-language question router mapping free text to queries | `answerQuestion()` |
| src/server.ts | MCP server entrypoint: 14 tools, 3 resources, 3 prompts (stdio) | `createServer()`, `main()` |
| tests/normalize.test.ts | Unit tests for name/date normalization | 11 tests |
| tests/datastore.test.ts | Dataset load/dedup invariant tests | 14 tests |
| tests/queries.test.ts | Query-engine behavior tests | 28 tests |
| tests/nlrouter.test.ts | NL-router routing tests (spec sample questions) | 29 tests |
| tests/server.test.ts | MCP handshake + tool-listing/invocation tests | 15 tests |
