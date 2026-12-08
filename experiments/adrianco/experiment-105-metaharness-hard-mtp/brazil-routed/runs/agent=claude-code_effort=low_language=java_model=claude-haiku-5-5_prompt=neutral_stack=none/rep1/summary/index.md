# Run Summary

## Surface

A Java 17 / Maven MCP (Model Context Protocol) server answering natural-language
questions about Brazilian soccer. It loads five match CSVs (Brasileirão, Copa do
Brasil, Libertadores, an extended-stats file, and a historical 2003–2019 file) plus
the FIFA player CSV from `data/kaggle/`, de-duplicates overlapping match rows, and
exposes nine JSON-RPC tools over stdio for match/team/player/competition queries and
statistics.

## Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| `src/main/java/.../Main.java` | Boots the server: loads `data/kaggle`, serves stdio | `main()` |
| `src/main/java/.../McpServer.java` | JSON-RPC 2.0 over NDJSON stdio; `initialize`/`ping`/`tools/list`/`tools/call` | `serve()`, `handle()` |
| `src/main/java/.../Tools.java` | Tool catalogue (9 tools) + JSON schemas + arg validation + text formatting | `definitions()`, `call()` |
| `src/main/java/.../SoccerQueries.java` | Read-only analytics: match filter, team record, head-to-head, standings, stats, ranking, player search | `findMatches`, `teamRecord`, `headToHead`, `standings`, `statistics`, `rankTeams`, `findPlayers` |
| `src/main/java/.../SoccerData.java` | Loads/parses/de-duplicates all 6 CSVs; date & money parsing; state unification | `load()` |
| `src/main/java/.../TeamNames.java` | Team-name normalisation (accents, state suffixes, token matching) | `normalise`, `matches`, `parse` |
| `src/main/java/.../Csv.java` | CSV reader with header map | `readWithHeader()` |
| `src/main/java/.../Json.java` | Hand-rolled JSON parse/write | `parse()`, `write()` |
| `src/main/java/.../{Match,Team,Player}.java` | Immutable domain records | records |
| `src/test/java/.../*.java` | 45 JUnit 5 tests across 5 suites + fixtures | see below |

## Control flow

`Main` → `SoccerData.load(data/kaggle)` builds an immutable snapshot (overlap-dedup on
competition+score+date±1day+compatible club names) → wrapped in `SoccerQueries` →
`Tools` adapts queries to MCP text responses → `McpServer.serve()` reads NDJSON
requests from stdin and routes `tools/call` to `Tools.call()`.

## Tests

- `SoccerQueriesScenariosTest` (15) — query logic on synthetic fixtures
- `McpServerTest` (9) — JSON-RPC protocol (initialize, tools/list, tools/call, errors)
- `TeamNamesTest` (9) — name normalisation/matching
- `JsonAndCsvTest` (6) — JSON + CSV round-trips
- `RealDatasetTest` (6) — smoke tests against the real CSVs (guarded by `assumeTrue` on
  data presence; data is present in this run, so it executed)

See `../findings.jsonl` and `../evaluation.md`.
