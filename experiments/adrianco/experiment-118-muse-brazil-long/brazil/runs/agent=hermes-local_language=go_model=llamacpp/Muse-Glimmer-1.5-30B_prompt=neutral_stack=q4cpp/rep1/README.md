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

## Implementation (Go MCP server)

Stdio JSON-RPC 2.0 MCP server over the six CSVs above (23,953 matches,
18,207 players; one undated "NA" Libertadores row is skipped).

    go build -o bsc-mcp .
    ./bsc-mcp                # data from data/kaggle (or DATA_DIR / -data <dir>)
    go test ./...

Tools: `search_matches`, `head_to_head`, `team_stats`, `standings`,
`search_players`, `top_players`, `dataset_stats`, `biggest_wins`,
`team_competitions`, `list_competitions`, `dataset_info`, and `ask` for
natural-language questions (e.g. "Who won the 2019 Brasileirão?",
"What matches did Palmeiras play in 2023?", "Show me the biggest wins").

Team names are normalized (state suffixes, accents, aliases such as
"Sport Club Corinthians Paulista" -> Corinthians, and Atlético-MG/-PR/-GO
kept distinct); dates in ISO, datetime, and DD/MM/YYYY forms are parsed.
