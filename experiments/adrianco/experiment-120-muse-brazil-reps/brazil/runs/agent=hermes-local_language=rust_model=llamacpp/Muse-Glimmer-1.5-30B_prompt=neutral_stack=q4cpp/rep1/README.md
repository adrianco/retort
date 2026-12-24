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

## Implementation (Rust, zero dependencies)

MCP server over stdio (JSON-RPC 2.0): `cargo run --release` (data dir via
`$DATA_DIR`, default `data/kaggle`). Tools: `find_matches`, `head_to_head`,
`team_stats`, `standings`, `search_players`, `top_players`,
`competitions_for_team`, `biggest_wins`, `averages`, `dataset_info`, and a
natural-language `ask` router. All six CSVs are loaded (23,954 matches,
18,207 players); team names are accent/suffix-normalized (Palmeiras-SP ==
Palmeiras, Athletico Paranaense == Atletico-PR) and overlapping sources are
deduplicated for standings/head-to-head. Tests: `cargo test` (BDD-style,
fixtures + real datasets).
