# Brazilian Soccer MCP Server

TypeScript MCP server (stdio, official `@modelcontextprotocol/sdk`) over the
six Kaggle datasets in `data/kaggle/` (17,134 unique matches after cross-file
deduplication, 18,207 players). See `TASK.md` for the full specification.

## Run

    npm install
    npm run build
    npm start            # stdio MCP server (DATA_DIR env overrides data dir)
    npm run cli -- h2h Flamengo Fluminense
    npm test             # build + node:test (17 tests)

## Tools

search_matches, head_to_head, team_stats, standings, search_players,
top_players, biggest_wins, average_goals, best_team, competitions_for_team,
derbies, compare_seasons, dataset_info

## Design

- `src/normalize.ts` — accent/case folding, state-suffix (`Palmeiras-SP`)
  and country-suffix (`Barcelona-EQU`) stripping, alias table, ISO /
  `DD/MM/YYYY` / datetime parsing, position groups.
- `src/data.ts` — dependency-free CSV parser plus one loader per file,
  mapping all six schemas onto unified `Match`/`Player` types; exact
  cross-file duplicates (teams+score+season+competition) collapsed.
- `src/query.ts` — pure query engine: match search, head-to-head, team
  stats, standings (3/1/0, GD then GF), biggest wins, averages, derbies,
  player search, plus spec-shaped text formatters.
- `src/mcp.ts` / `src/server.ts` — MCP tool registration; `src/cli.ts` —
  equivalent CLI front-end for smoke tests.

Note: the FIFA file contains no Flamengo/Palmeiras/Corinthians club rows
(Brazilian clubs present include Fluminense, Santos, Grêmio, Cruzeiro...),
so club queries are tested against those.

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
