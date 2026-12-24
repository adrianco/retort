# Brazilian Soccer MCP with spec and basic data sets

## Specification
brazilian-soccer-mcp-guide.md

## Implementation (TypeScript, zero runtime dependencies)

MCP server over stdio (JSON-RPC 2.0: `initialize`, `ping`, `tools/list`, `tools/call`) in `src/`.
Data is loaded in memory from all six `data/kaggle/*.csv` files (23,954 matches, 18,207 players).
Team names are normalized (accents, state suffixes like `-SP`, aliases such as `Vasco` → `Vasco da Gama`;
state suffix disambiguates Atlético-MG/-PR/-GO) and dates are parsed from ISO, ISO+time, and `DD/MM/YYYY`.

Tools (18): `search_matches`, `head_to_head`, `team_stats`, `standings`, `competition_stats`,
`biggest_wins`, `best_record`, `most_goals`, `competitions_for_team`, `derbies`, `last_match`,
`search_players`, `top_brazilian_players`, `players_by_club`, `forwards_by_club`,
`brazilian_players_at_brazilian_clubs`, `dataset_info`, and `query` (natural language).
Standings use a single source per season (historico ≤2019, Brasileirão >2019) to avoid double-counting
overlapping files. Verified: 2019 Brasileirão → Flamengo, 90 pts.

Run: `npm install && npm run build && npm start`
Test: `npm test` (15 node:test cases, incl. GWT scenarios and the 20 sample questions)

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
