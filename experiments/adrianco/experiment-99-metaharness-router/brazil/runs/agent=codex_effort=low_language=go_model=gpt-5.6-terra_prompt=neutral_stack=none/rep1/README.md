# Brazilian Soccer MCP with spec and basic data sets

## Running the server

This repository contains a stdio MCP server implemented in Go. It loads all six
CSV files at startup and exposes `search_matches`, `team_stats`, `head_to_head`,
`search_players`, `standings`, and `competition_stats`.

```sh
go run .
```

Run it from the repository root, or set `SOCCER_DATA_DIR` to a directory that
contains `data/kaggle`. The server uses newline-delimited JSON-RPC on standard
input/output and implements `initialize`, `tools/list`, and `tools/call`.

```sh
go test ./...
```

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
