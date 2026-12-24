# Brazilian Soccer MCP Server

MCP server (stdio, newline-delimited JSON-RPC 2.0, Python stdlib only —
no third-party dependency) over the six Kaggle datasets in `data/kaggle/`
(~17.9k deduplicated matches, 18,207 FIFA players). It exposes 15 tools
for match, team, player, competition and statistical queries, plus a
natural-language `ask` tool covering the sample questions in `TASK.md`.

## Run

    python -m soccer serve            # MCP stdio server
    python -m soccer ask "Who won the 2019 Brasileirão?"
    python -m soccer ask "Show me all Flamengo vs Fluminense matches"
    python -m soccer tool standings '{"season": 2019, "limit": 5}'
    pip install .                     # provides `brazilian-soccer-mcp` / `brazilian-soccer`

## Tools

`search_matches`, `head_to_head`, `team_statistics`, `standings`,
`biggest_wins`, `competition_statistics`, `search_players`,
`top_players`, `players_by_club`, `last_match_between`,
`competitions_for_team`, `derbies`, `compare_seasons`,
`dataset_summary`, `ask`

## Design notes

- All six CSVs load into unified `Match`/`Player` records
  (`soccer/loaders.py`); duplicate fixtures across files are
  deduplicated (season + competition group + teams + score for
  round-robin leagues, date-aware for knockout ties, whose two legs
  legitimately repeat pair and score). 2019 Brasileirão standings
  computed this way reproduce the spec example exactly: Flamengo
  90 pts (28W-6D-4L), Santos 74, Palmeiras 74.
- Team names are normalized for state suffixes (`Palmeiras-SP`,
  `Botafogo RJ`), country suffixes (`Nacional (URU)`), legal names
  (`Sport Club Corinthians Paulista`, `Sport Recife`), accents and
  the two ambiguous Atlétcos (`Atlético-MG` vs `Athletico-PR`).
  Dates parse as ISO, ISO-with-time, or `DD/MM/YYYY`.
- Standings, win rates, averages and head-to-head records are
  calculated from match results, not stored.

## Tests

    python -m pytest -q        # 48 tests, BDD-style Given/When/Then

Tests use the real datasets (loaded once) for integration scenarios
from TASK.md and synthetic inputs for normalization units.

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
