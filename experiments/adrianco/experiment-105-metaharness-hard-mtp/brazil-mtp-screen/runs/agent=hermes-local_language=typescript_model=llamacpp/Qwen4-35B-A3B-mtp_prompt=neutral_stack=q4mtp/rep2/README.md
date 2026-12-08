# Brazilian Soccer MCP Server

An MCP (Model Context Protocol) server that exposes a knowledge-graph interface
over six Brazilian soccer datasets, so an LLM client can answer natural-language
questions about players, teams, matches, and competitions.

Built to the specification in `TASK.md` / `brazilian-soccer-mcp-guide.md`.

## Quick start

```bash
npm install          # install dependencies
npm run build        # compile TypeScript to dist/
npm test             # run the vitest suite (97 tests)
npm start            # run the compiled server over stdio
npm run dev          # run from source with tsx
```

The server speaks MCP over **stdio**. Point any MCP client at:

```bash
node dist/src/server.js
```

Optionally set `BRAZILIAN_SOCCER_DATA_DIR` to override the default `data/kaggle/`
location (the server walks up from its own module to find `data/kaggle/`).

## Architecture

| File | Responsibility |
|------|----------------|
| `src/csv.ts` | Dependency-free CSV parser (BOM, CRLF, quoted fields) |
| `src/normalize.ts` | Team-name normalization (accents, state suffixes, corporate tokens, alias table), date/number parsing |
| `src/types.ts` | Domain types (MatchRecord, PlayerRecord, filters, results) |
| `src/datastore.ts` | Loads + merges all six CSVs into one in-memory knowledge graph with indexes |
| `src/queries.ts` | Pure query engine: match search, head-to-head, standings, stats, players, derbies |
| `src/format.ts` | Plain-text formatting for tool/resource responses |
| `src/nlrouter.ts` | Deterministic natural-language question router |
| `src/server.ts` | MCP server: tools, resources, prompts (stdio entry point) |

### Knowledge graph

Six heterogeneous CSVs are unified into a single model:

```
Competition 1—* Match *—2 Team
Team        1—* Player (via normalized club names)
```

Matches that appear in several files (the same Brasileirão fixture can be in up
to three) are de-duplicated on
`(competition, season, date, normalized home team, normalized away team)` and
merged field-by-field so the richest data survives (round, stadium, match
stats). A second fuzzy pass merges records whose kick-off date is off by a day
(a timezone artifact in `BR-Football-Dataset.csv`). Goal values of `NA`/`-`
become `null` and are excluded from aggregates; where another file has the real
score it is backfilled.

### Team-name normalization

The datasets use inconsistent conventions ("Palmeiras-SP", "Palmeiras",
"Sport Club Corinthians Paulista", "América FC (Minas Gerais)"). The normalizer
strips accents, state/country suffixes and corporate tokens, then applies a
curated alias table. Critically, similar clubs from different states stay
**distinct** (Atlético-MG / Atlético-PR / Atlético-GO, América-MG / América-RN,
Botafogo-RJ / Botafogo-SP / Botafogo-PB) via explicit disambiguation aliases.

## MCP surface

### Tools (14)

- `search_matches` — by team/home/away, competition, season, date range
- `head_to_head` — all matches between two teams, win/draw/loss, goals
- `team_stats` — W/D/L record, goals, points, win rate, form (venue/season/competition filters)
- `competitions_for_team` — every competition a team appeared in
- `standings` — league table computed from results (champion, optional relegation zone)
- `team_rankings` — rank teams by points/goals/wins/goal difference
- `league_stats` — goals per match, home/draw/away win rates, highest-scoring match
- `biggest_wins` — largest goal margins
- `venue_records` — best home/away records by win rate
- `search_players` — FIFA database by name/nationality/club/position/rating/age
- `club_player_summary` — player counts + average rating per club
- `find_derbies` — matches between traditional rivals
- `dataset_info` — overview of the underlying files
- `answer_question` — free-form natural-language question router

### Resources (3)

- `soccer://datasets` — dataset overview (JSON)
- `soccer://competitions` — competitions with match counts and season coverage
- `soccer://teams` — every team with canonical key and match count

### Prompts (3)

- `season_review` — full season review (standings + stats + biggest wins)
- `head_to_head_report` — two-team comparison report
- `player_report` — player search/profile by criteria

## Testing

`npm test` runs the vitest suite (BDD-style scenarios, per the spec's testing
approach):

- `tests/normalize.test.ts` — name/date/number normalization
- `tests/datastore.test.ts` — loading, cross-file de-duplication, data quality
- `tests/queries.test.ts` — the five required capability categories
- `tests/nlrouter.test.ts` — the spec's sample questions (≥20)
- `tests/server.test.ts` — full client↔server handshake over in-memory transport

Performance: the whole dataset (~17k matches, 18k players) loads in well under
a second and every query is an in-memory scan, far inside the spec's 2s/5s
latency budgets.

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

## Specification
brazilian-soccer-mcp-guide.md (identical to TASK.md)