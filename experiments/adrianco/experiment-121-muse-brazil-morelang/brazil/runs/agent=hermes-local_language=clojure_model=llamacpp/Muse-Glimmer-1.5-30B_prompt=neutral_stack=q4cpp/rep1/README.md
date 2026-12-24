# Brazilian Soccer MCP Server (Clojure)

MCP server (JSON-RPC 2.0 over stdio, one JSON message per line) answering
queries about Brazilian soccer from the six Kaggle CSVs in `data/kaggle/`.

Run:

    clojure -M:run            # data dir defaults to data/kaggle
    clojure -M:run -- --data-dir /path/to/csvs

Test:

    clojure -M:test           # 20 tests, 66 assertions

## Tools (12)

find_matches (team/opponent/competition/season/date range, home/away only),
head_to_head, team_stats, standings (calculated 3/1/0), search_players,
top_players, biggest_wins, average_stats, latest_match, derby_matches,
team_competitions, data_summary.

## Design

- `src/bsoccer/normalize.clj` — accent stripping, state-suffix (`Palmeiras-SP`)
  removal, parentheticals, full-name aliases, ISO + `dd/MM/yyyy` dates.
- `src/bsoccer/loader.clj` — all six CSVs normalized to unified match/player
  records; missing files are skipped with a warning.
- `src/bsoccer/query.clj` — filtering, head-to-head, team stats, standings,
  player search, aggregates, derbies.
- `src/bsoccer/mcp.clj` — JSON-RPC dispatch (initialize, ping, tools/list,
  tools/call); pure `handle-request` so it is unit-testable without stdio.
- `src/bsoccer/core.clj` — entry point / CLI.

Optional external APIs (API-Football, TheSportsDB, Wikipedia) were not used;
the provided datasets cover all required capabilities.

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
