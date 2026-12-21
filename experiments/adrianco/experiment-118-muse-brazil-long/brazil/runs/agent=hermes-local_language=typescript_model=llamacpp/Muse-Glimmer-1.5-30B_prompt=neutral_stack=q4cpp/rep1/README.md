# Brazilian Soccer MCP Server

TypeScript MCP (stdio) server over the Kaggle datasets in `data/kaggle/` (see
Data Sources below). No database or external API is required.

## Run

    npm install
    npm run build
    npm start            # DATA_DIR env var overrides data/kaggle

## Tools

- `ask` — natural-language questions, e.g. "Who won the 2019 Brasileirão?",
  "Show me all Flamengo vs Fluminense matches", "What is Corinthians' home
  record in 2022?", "Find all Brazilian players"
- `search_matches`, `head_to_head`, `last_match`, `team_stats`, `standings`,
  `search_players`, `biggest_wins`, `competition_stats`, `dataset_info`

## Implementation notes

- `src/csv.ts` — dependency-free CSV parser (quoted fields, BOM, CRLF).
- `src/normalize.ts` — accent-insensitive team canonicalization (state suffixes,
  country codes, long official names; `Atlético-MG` vs `-GO` vs `-PR` kept
  distinct), ISO / `DD/MM/YYYY` date parsing, competition mapping.
- `src/loaders.ts` — loads all 6 CSVs into unified `Match`/`Player` records and
  de-duplicates fixtures that appear in multiple source files (same teams +
  score within 7 days), so standings are not triple-counted.
- `src/store.ts` — match/team/standings/player queries and aggregates.
- `src/format.ts` — answer formatting and the natural-language router.
- `src/server.ts` — MCP tool registration on stdio.

## Tests

    npm test    # builds, then runs node:test suites in tests/

Tests cover the CSV parser, normalization, fixture-based store queries, and the
real datasets (all 6 files load; 2019 Brasileirão standings give Flamengo
90 pts from 38 matches; 25 sample questions return substantive answers).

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
