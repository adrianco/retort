# Brazilian Soccer MCP Server

Go implementation of the MCP server specified in `TASK.md` /
`brazilian-soccer-mcp-guide.md`. Stdlib only — no external dependencies.

## Run

    go run .                    # loads data/kaggle, serves MCP over stdio
    go run . -data /path/to/kaggle
    go build -o brazilian-soccer-mcp .

Protocol: newline-delimited JSON-RPC 2.0 on stdio (`initialize`,
`tools/list`, `tools/call`, `resources/list|read`, `prompts/list|get`,
`ping`; notifications get no reply).

## Tools

- `search_matches` — by team/opponent, home/away, competition, season, date range
- `head_to_head`, `team_statistics`, `standings` (calculated from matches),
  `top_scoring_teams`, `biggest_wins`, `competition_statistics`, `best_record`
  (home/away win-rate ranking), `derbies`, `competitions_for_team`
- `search_players` (name, nationality, club, position or group such as
  `forward`, min Overall), `brazilian_players_by_club`
- `ask` — natural-language front end ("Who won the 2019 Brasileirão?",
  "Flamengo vs Fluminense", "Top Brazilian players", "When did Flamengo
  last play Corinthians?" …)
- `dataset_summary`

## Data handling

All six CSVs in `data/kaggle/` are loaded (17,351 deduplicated matches,
18,207 players). Team names are normalized across files (`Palmeiras-SP`,
`Flamengo - RJ`, `Sport Club Corinthians Paulista`, `São Paulo`/`Sao Paulo`,
`Atlético-MG` vs `Atletico Mineiro`, `EC Bahia`, `Vasco Da Gama RJ`, …),
dates in ISO / `DD/MM/YYYY` / datetime forms are parsed, and identical
matches appearing in several files (with ±1-day date shifts) are
deduplicated so standings are not double-counted — verified: 2019
Brasileirão champion Flamengo, 90 pts.

## Tests

    go test ./...

Fixture-based tests for every loader and query, MCP protocol tests, a
14-question natural-language suite, and a real-data test against
`data/kaggle`.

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
