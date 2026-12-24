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

A Model Context Protocol server over stdio (JSON-RPC 2.0, newline-delimited).
CSV parsing, JSON parsing/serialisation and the MCP transport are implemented
in-tree (`src/json.rs`, `src/data.rs`, `src/mcp.rs`), so it builds offline.

    cargo build --release
    ./target/release/brazilian-soccer-mcp          # data dir: $BRAZILIAN_SOCCER_DATA_DIR or ./data/kaggle

Tools: `search_matches`, `head_to_head`, `team_stats`, `standings`,
`search_players`, `competition_stats`, `biggest_wins`, `top_teams_by_goals`,
`natural_language_query`, `dataset_info`. The natural-language tool answers
head-to-head, standings, team-record, player, derby, average-goals and
biggest-wins questions deterministically (no LLM call). Team names are
canonicalised across naming variants (state suffixes, accents, full club
names; Atletico-MG and Atletico-PR stay distinct), ISO and DD/MM/YYYY dates
are handled, and league statistics de-duplicate fixtures repeated across the
overlapping league files.

Tests (real datasets + a synthetic fixture):

    cargo test
