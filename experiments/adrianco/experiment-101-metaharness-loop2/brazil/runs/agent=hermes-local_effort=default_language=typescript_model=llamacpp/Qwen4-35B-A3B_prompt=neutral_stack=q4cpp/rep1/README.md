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

---

# Implementation: Brazilian Soccer MCP Server (TypeScript)

An MCP (Model Context Protocol) server, built with the official
`@modelcontextprotocol/sdk`, that turns the six Kaggle datasets above into a
queryable knowledge graph for Brazilian soccer. It answers natural-language
questions about players, teams, matches and competitions when connected to an
LLM over stdio.

## Quick start

```bash
npm install
npm run build     # tsc -> dist/
npm start         # serves MCP over stdio (optionally: npm start -- /path/to/data)
npm test          # 54 BDD-style tests (node:test) incl. MCP protocol integration
```

Register with an MCP client, e.g. Claude Desktop / any stdio client:

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "node",
      "args": ["/absolute/path/to/repo/dist/index.js"]
    }
  }
}
```

## Architecture

- `src/csv.ts` — dependency-free CSV parser (quoted fields, BOM, CRLF,
  embedded newlines) tuned for the Kaggle exports.
- `src/normalize.ts` — the data-quality layer required by the spec:
  - team-name normalization ("Palmeiras-SP" / "SE Palmeiras" / "Palmeiras" →
    `palmeiras`; "Sport Club Corinthians Paulista" → `corinthians`; accents
    stripped; Atlético-MG vs Atlético-PR vs Atlético-GO kept distinct),
  - multi-format date parsing (ISO, ISO-with-time, Brazilian DD/MM/YYYY),
  - fuzzy `teamMatches` for partial queries.
- `src/store.ts` — loads all six CSVs into unified `Match`/`Player` records,
  drops scoreless rows, and **deduplicates cross-file overlaps** (the two
  Brasileirão files share ~2,700 fixtures from 2012–2019; without dedup the
  2019 standings showed 180-point seasons). Builds team/competition/season
  indexes. Load time ≈ 250 ms for ~24k matches + 18k players.
- `src/query.ts` — the query engine implementing all five spec capability
  categories: match search (team/date-range/competition/season/round),
  head-to-head, team stats (W/D/L, goals, venue splits), player search
  (name/nationality/club/position/rating), computed league standings
  (3-1-0 points), league averages, biggest wins, best home records, and
  cross-file club overviews.
- `src/server.ts` — MCP tool layer: 15 tools with zod input schemas.
- `src/index.ts` — stdio entry point.

## Tools exposed

| Category | Tools |
|----------|-------|
| Matches | `find_matches`, `last_meeting`, `head_to_head` |
| Teams | `team_stats`, `top_scoring_teams`, `competitions_for_team` |
| Players | `find_players`, `players_by_club`, `club_overview` |
| Competitions | `standings`, `list_seasons` |
| Statistics | `league_averages`, `biggest_wins`, `best_home_record` |
| Meta | `dataset_info` |

## Testing

`tests/` contains BDD-style Given/When/Then scenario tests (`node:test`):

- `units.test.ts` — CSV parsing, team-name normalization, date formats.
- `query.test.ts` — the spec's Gherkin scenarios plus its sample-question
  table (match/team/player/competition/statistical queries, cross-file
  joins, deduplication).
- `mcp.test.ts` — full MCP protocol integration over `InMemoryTransport`
  (handshake, `tools/list`, `tools/call` for several tools, error handling)
  and the spec's performance budgets (simple lookups < 2 s, aggregates < 5 s;
  measured in milliseconds).

Run: `npm test` (54 tests). Note: the FIFA dataset is the 2019 edition, so
clubs like Flamengo/São Paulo are absent from player data while Brazilian
clubs such as Santos, Grêmio and Atlético Mineiro are present — tests are
written against what the data actually contains.
