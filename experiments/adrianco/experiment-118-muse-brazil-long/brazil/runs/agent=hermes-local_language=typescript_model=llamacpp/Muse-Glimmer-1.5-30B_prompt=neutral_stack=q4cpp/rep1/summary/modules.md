# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/index.ts | Executable entrypoint; runs the MCP server over stdio | `#!/usr/bin/env node` → `main()` |
| src/server.ts | Builds the MCP server and registers 10 tools; wires store + formatters | `createServer(dataDir)`, `main()` |
| src/store.ts | In-memory query engine over matches/players (search, H2H, stats, standings) | `SoccerStore`, `MatchFilter`, `TeamStats`, `StandingRow`, `isDerby`, `RIVAL_PAIRS` |
| src/loaders.ts | Reads the 6 CSVs into unified `Match`/`Player` records; cross-source fixture dedup | `loadAll()`, `loadMatches()`, `loadPlayers()`, `Match`, `Player`, `LoadedData` |
| src/normalize.ts | Accent/suffix-insensitive team & competition canonicalization, date & season parsing, position groups | `normalizeText`, `canonicalTeam`, `teamKey`, `parseDate`, `seasonOf`, `canonicalCompetition`, `competitionMatches`, `positionInGroup`, `POSITION_GROUPS` |
| src/csv.ts | Dependency-free CSV parser (quoted fields, escaped quotes, BOM, CRLF) + int/float coercion | `parseCsv`, `parseIntOrNull`, `parseFloatOrNull` |
| src/format.ts | Text formatters for tool output + natural-language `ask` router | `fmtMatch`, `fmtPlayer`, `fmtTeamStats`, `fmtStandings`, `fmtHeadToHead`, `answerQuestion` |
| tests/soccer.test.ts | node:test suite: parser, normalization, fixture store, real-data assertions, 25 sample questions | 16 test cases across 5 `describe` blocks |
