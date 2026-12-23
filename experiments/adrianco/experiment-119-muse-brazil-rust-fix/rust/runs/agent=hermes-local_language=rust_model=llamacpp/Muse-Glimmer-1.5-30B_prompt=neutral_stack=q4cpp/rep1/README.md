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

## Implementation (Rust)

MCP server (JSON-RPC 2.0 over newline-delimited stdio), no network needed:

    cargo build --release
    ./target/release/brazilian-soccer-mcp            # data dir: data/kaggle
    ./target/release/brazilian-soccer-mcp --data-dir /path/to/csvs
    BRAZILIAN_SOCCER_DATA_DIR=/path/to/csvs ./target/release/brazilian-soccer-mcp

Tools: `search_matches`, `head_to_head`, `team_stats`, `standings`
(default Brasileirão), `search_players`, `biggest_wins`,
`competition_stats`, `dataset_info`, `ask` (heuristic natural-language
routing). Each returns human-readable text plus `structuredContent`.

`src/lib.rs` loads all six CSVs (missing files tolerated), normalises
team names (accent folding, `-SP`/`-RJ` suffixes, `Atletico-MG` vs
`Atletico-PR`, full names), parses `YYYY-MM-DD`, datetimes and
`DD/MM/YYYY`, and de-duplicates across files (BR-Football dates are
+1 day by timezone, so dedup uses season + teams + score, ±2 days).
`src/main.rs` implements `initialize` / `ping` / `tools/list` /
`tools/call`.

Tests: `cargo test` — unit tests for normalisation/dates, BDD-style
integration tests on a synthetic fixture plus the real datasets
(including 2019 Brasileirão de-duplicating to exactly 380 matches,
Flamengo top on 90 points).
