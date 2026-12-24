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

## Implementation (Go, stdlib only)

An MCP server over stdio (JSON-RPC 2.0: `initialize`, `tools/list`,
`tools/call`, `ping`). No external dependencies.

    go build -o brazilian-soccer-mcp .
    ./brazilian-soccer-mcp -data data/kaggle   # stdio MCP server

Tools: `search_matches`, `head_to_head`, `team_stats`, `standings`,
`search_players`, `competition_stats`, `biggest_wins`, `best_records`,
`list_competitions`, `list_teams`, `ask` (natural-language questions),
`server_info`.

Notes on the data: all 6 CSVs are loaded; unscored rows (`NA`/`-`) are
dropped. The match files overlap heavily, so fixtures are deduplicated
on canonical teams + score + competition within a 2-day window (sources
disagree by a day on kick-off dates). Team names are normalised by
accent folding and state-suffix handling — `Atletico-PR` vs
`Atletico-MG` vs `Atletico-GO` and `Botafogo RJ` vs `Botafogo PB` stay
distinct, while `Palmeiras-SP`/`Palmeiras` and `São Paulo`/`Sao Paulo`
merge. Standings are computed from deduped matches (verified: 2019
Flamengo 90 pts, 2012 Fluminense 77, 2022 Palmeiras 85). Loading all
data takes ~0.1 s; `ask` routes ~20 sample questions (see
`features/scenarios.md`).

    go test ./...   # unit fixtures + real-data integration tests
