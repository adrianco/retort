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

## Implementation (Swift)

Dependency-free SwiftPM package (Foundation only, Swift 5.9 language mode).

- `Sources/BrazilianSoccer/` — library: RFC-4180 CSV parser (Unicode-scalar
  based, so CRLF is handled correctly), team-name normalization (state
  suffixes, accents, `Atletico-MG` vs `Athletico-PR`, long/full names),
  multi-format date parsing (ISO, ISO+time, `DD/MM/YYYY`), loaders for all
  6 CSVs in `data/kaggle/`, query engine, heuristic natural-language
  routing, and a stdio JSON-RPC 2.0 MCP server.
- `Sources/BrazilianSoccerMCP/` — executable `brazilian-soccer-mcp`.
  Data dir: `$BRAZILIAN_SOCCER_DATA_DIR`, `./data/kaggle`, or relative to
  the executable. Loads 19,200 deduped matches and 18,207 players
  (the same fixture appears in up to three source files, e.g. 2019
  Brasileirão in `Brasileirao_Matches.csv`, `novo_campeonato_brasileiro.csv`,
  and BR-Football `Serie A`; duplicates are dropped by date/teams/score).

Tools: `search_matches`, `head_to_head`, `team_statistics`,
`competition_standings`, `search_players`, `top_players`, `biggest_wins`,
`average_goals_per_match`, `best_records`, `query` (natural language).
Resources: `soccer://summary`, `soccer://competitions`.

Build / test / run:

    swift build
    swift test        # 20 XCTest tests, incl. fixture + real-data tests
    swift run brazilian-soccer-mcp   # stdio MCP server

Example (JSON-RPC over stdin/stdout): `tools/call` with
`{"name":"query","arguments":{"question":"What is the average goals per match in the Brasileirão?"}}`
returns `Average goals per match: 2.51 over ... matches (Brasileirão)`.
