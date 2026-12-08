# Modules

The task (`TASK.md`): build an MCP (Model Context Protocol) server that exposes a
Brazilian-soccer knowledge graph built from six Kaggle CSVs (five match files plus one
FIFA player file), answering natural-language questions about matches, teams, players,
competitions and aggregate statistics over MCP stdio tools.

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | MCP server over stdio; registers 11 tools that wrap the query layer and format results | `createServer(store)`, `main()`, `ok`/`fail`/`resolveFamily` helpers |
| src/data.ts | Loads/unifies the six CSVs into normalised records; builds a deduplicated canonical match set and team/club indexes | `DataStore` class, `defaultDataDir()` |
| src/queries.ts | Pure query layer over `DataStore`: match search, head-to-head, team stats, standings, relegation, dataset stats, rankings, player search/stats | `searchMatches`, `headToHead`, `teamStats`, `teamCompetitions`, `computeStandings`, `inferRelegation`, `datasetStats`, `teamRankings`, `searchPlayers`, `playerStats`, `findPlayersByName`, `emptyClubMessage`, `derbyList`, `recordForTeam`, `scopedMatches`, `describeScope`, `RankingMetric` |
| src/format.ts | Renders query result objects into human-readable text blocks returned by the tools | `formatMatchSearch`, `formatHeadToHead`, `formatTeamStats`, `formatTeamCompetitions`, `formatStandings`, `formatRelegation`, `formatDatasetStats`, `formatRankings`, `formatPlayerSearch`, `formatPlayerDetails`, `formatPlayerStats`, `formatDataOverview`, `formatDerbies`, `formatMatchLine`, `formatPlayerLine` |
| src/normalize.ts | Team-name/club normalisation, accent folding, multi-format date parsing, competition-family resolution, derby detection | `normalizeTeam`, `stripAccents`, `foldText`, `teamsMatch`, `isValidTeam`, `parseDate`, `parseNullableInt`, `parseNullableFloat`, `parseSeason`, `resolveCompetitionFamily`, `positionFamily`, `isDerby`, `FAMILY_LABELS`, `DERBIES` |
| src/csv.ts | Minimal RFC 4180 CSV parser (BOM, CRLF/LF, quoted fields, ragged rows) | `parseCsv`, `parseCsvTable`, `readCsvTable`, `CsvTable` |
| src/types.ts | Shared domain types for matches, players, teams, standings, records, data sources | `MatchRecord`, `PlayerRecord`, `TeamRef`, `StandingRow`, `RecordSummary`, `MatchStats`, `DataSourceInfo`, `SourceFileId`, `CompetitionFamily`, `PositionFamily` |
| src/demo.ts | Runs 25 spec sample questions through the query layer, printing formatted answers | `runSampleQuestions(store)`, `main()`, `DemoAnswer` |
| tests/csv.test.ts | CSV parser tests | 8 tests |
| tests/data.test.ts | DataStore loading / canonical / index tests | 11 tests |
| tests/matches.test.ts | Match search & head-to-head tests | 12 tests |
| tests/mcp.test.ts | MCP tool registration / end-to-end tool tests | 7 tests |
| tests/normalize.test.ts | Normalisation, date, competition-family tests | 18 tests |
| tests/players.test.ts | Player search / stats tests | 11 tests |
| tests/sample-questions.test.ts | Spec sample-question suite (via demo query list) | 8 tests |
| tests/standings.test.ts | Standings & relegation tests | 8 tests |
| tests/stats.test.ts | Dataset stats & rankings tests | 10 tests |
| tests/teams.test.ts | Team stats / competitions tests | 10 tests |
| tests/helpers.ts | Shared test fixtures/utilities (no test cases) | — |
