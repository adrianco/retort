# Brazilian Soccer MCP with spec and basic data sets

## Specification
brazilian-soccer-mcp-guide.md

## Data Sources
Kaggle data can't be downloaded without an account so these (freely available with attribution) data sets have been downloaded for use here:

https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro
- License: Attribution 4.0 International (CC BY 4.0)
- data/kaggle/Brasileirao_Matches.csv
- data/kaggle/Brazilian_Cup_Matches.csv
- data/kaggle/Libertadores_Matches.csv

https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches
- License: CC0: Public Domain
- data/kaggle/BR-Football-Dataset.csv

https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019
- License: World Bank - Attribution 4.0 International (CC BY 4.0)
- data/kaggle/novo_campeonato_brasileiro.csv

https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data
- License: Apache 2.0
- data/kaggle/fifa_data.csv

## Implementation

An MCP (Model Context Protocol) server that turns the datasets above into a
queryable knowledge graph of Brazilian soccer — players, teams, matches and
competitions — so an LLM client can answer natural-language questions like
"Who won the 2019 Brasileirao?" or "Compare Flamengo and Fluminense
head-to-head".

Built with TypeScript, the official `@modelcontextprotocol/sdk` (stdio
transport) and zod v4 schemas. No runtime dependencies beyond the SDK.

### Quick start

```sh
npm install
npm run build     # tsc -> dist/
npm test          # build + 103 tests (unit, integration, end-to-end MCP)
npm run demo      # answer 28 sample questions from the spec
npm start         # serve on stdio (for MCP clients)
```

The server loads all CSVs from `data/kaggle/` at startup (~1s). Override the
location with `BRAZILIAN_SOCCER_DATA_DIR` or pass a directory as argv[2].

### Tools (13)

| Tool | Purpose |
| --- | --- |
| `list_data_sources` | Row counts and coverage of each CSV |
| `search_matches` | Filter by team(s), opponent, competition, season, date range, round, stage, derbies |
| `head_to_head` | All matches between two clubs + W/D/L summary |
| `list_derbies` | Tracked rivalries (Fla-Flu, Gre-Nal, etc.) with match counts |
| `team_stats` | Record overall / home / away, per season and per competition |
| `team_competitions` | Which competitions a club appeared in |
| `standings` | League table computed from results (Brazilian tie-breakers) |
| `relegations` | Inferred relegation (bottom-4 missing next season; flagged as inference) |
| `dataset_stats` | Goals, win rates, biggest wins, season comparisons |
| `team_rankings` | Rank clubs by points/wins/goals/win-rates/home/away metrics |
| `search_players` | FIFA extract: name, nationality, club, position, ratings |
| `player_details` | Full profile for one player |
| `player_stats` | Aggregates by club/nationality |

### Architecture

```
src/
  csv.ts        minimal RFC 4180 parser (BOM, quotes, CRLF)
  normalize.ts  team-name folding (accents, aliases, state suffixes),
                date/number parsing, competition families, derbies
  data.ts       DataStore: loads 6 CSVs, keeps every raw row with
                provenance plus a de-duplicated canonical set
  queries.ts    pure query functions (search, head-to-head, standings,
                rankings, player stats, relegation inference)
  format.ts     plain-text renderers for tool output
  server.ts     McpServer: registerTool + zod input schemas, stdio transport
  demo.ts       the 28 sample questions from the spec, end to end
tests/          node:test suites (see below)
```

Design notes:

- **Canonical match set.** The five match CSVs overlap (e.g. 1,032 rows shared
  between the historic file and the BR-Football dataset). The server keeps
  every raw row with source provenance and builds a de-duplicated canonical
  set using per-(competition, season) primary-source priority. Queries run
  against the canonical set by default and always state their scope.
- **Data quality.** Matches with `NA`/`-` goal values (100 rows) are kept as
  fixtures but excluded from statistics (`unavailableResults`). Team names
  are folded through an accent-insensitive normaliser with an alias table
  ("Atlético-MG" = "Atletico Mineiro" = "America MG"; "Palmeiras-SP" =
  "Palmeiras"), so name variants never split a club's record. Dates from both
  ISO and DD/MM/YYYY formats become ISO.
- **Foreign clubs.** The Libertadores file contains non-Brazilian clubs
  (River Plate, Nacional, ...). Ranking queries offer `brazilian_only` to
  exclude them, and player queries flag the known name-collision caveat
  (FIFA's "River Plate" is the Argentine club).
- **Graceful degradation.** Clubs present in match data but absent from the
  FIFA extract (e.g. Flamengo) return an explanatory message listing the
  clubs that *are* available, not an error.

### Tests

`npm test` runs 103 tests across 10 files:

- `csv.test.ts`, `normalize.test.ts` — parser and normalisation units
- `data.test.ts` — real-file loading, row counts, NA handling, dedup
- `matches.test.ts`, `teams.test.ts`, `standings.test.ts`, `stats.test.ts`,
  `players.test.ts` — scenario-driven query tests with facts verified
  against the data (2019 champion Flamengo 90 pts, Fla-Flu 44 meetings,
  biggest win São Paulo 9-1, Neymar 92, ...)
- `sample-questions.test.ts` — runs all 28 spec questions through the same
  code path as `npm run demo`
- `mcp.test.ts` — end-to-end: spawns the built server and speaks real
  JSON-RPC over stdio (initialize, tools/list, tools/call, error handling)
