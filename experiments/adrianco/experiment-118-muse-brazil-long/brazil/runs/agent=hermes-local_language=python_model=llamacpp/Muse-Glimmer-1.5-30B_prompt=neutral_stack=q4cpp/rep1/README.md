# Brazilian Soccer MCP Server

MCP server providing a knowledge-graph-style interface over Brazilian soccer
data: match search, head-to-head records, team statistics, standings
calculated from results, competition statistics, FIFA player search, and a
natural-language `answer_question` tool. See `TASK.md` for the specification.

## Setup

    python3 -m venv venv
    venv/bin/pip install -r requirements.txt

Data lives in `data/kaggle/` (six CSV files, already included). Override the
location with the `BRAZIL_DATA_DIR` environment variable.

## Run

    venv/bin/python -m brazil_soccer.server

Uses the official MCP SDK (FastMCP) over stdio when available, and falls
back to a built-in JSON-RPC stdio implementation of the same tools when the
SDK is missing or is a major version without FastMCP. Connect any MCP client
(e.g. Claude Code / Claude Desktop) with:

    {"command": "venv/bin/python", "args": ["-m", "brazil_soccer.server"],
     "cwd": "/path/to/this/repo"}

## Tools

- `search_matches`, `head_to_head`, `last_match_between`, `team_stats`,
  `team_competitions` — match and team queries
- `standings`, `competition_stats`, `best_record`, `most_goals_team`,
  `finals`, `derbies`, `season_comparison` — competition and statistics
- `search_players`, `top_players`, `players_by_position` — FIFA player data
- `answer_question` — natural-language questions (22 sample questions covered
  by tests, e.g. "Who won the 2019 Brasileirão?", "Show me all Flamengo vs
  Fluminense matches", "Who are the top Brazilian players?")
- `dataset_info` — files loaded, counts, per-competition coverage

## Tests

    venv/bin/python -m pytest tests/ -q

BDD-style (Given/When/Then) pytest scenarios covering all six data files,
team-name normalization, deduplication, standings, players, natural-language
intents, and both MCP transports. Loading takes ~0.6 s; all tests run in ~1 s.

## Data quirks handled

- **Duplicates across files**: the same fixture appears in several CSVs and
  `BR-Football-Dataset.csv` dates drift by a day or two, so matches are
  deduplicated on (unordered team pair, score per team) within a ±4-day
  window, first source wins. After dedup the 2019 Brasileirão standings
  reproduce the spec example exactly (Flamengo 90 pts, 28W-6D-4L).
- **Team names**: a two-pass normalizer resolves `Palmeiras-SP`/`Palmeiras`,
  `São Paulo`/`Sao Paulo`, `Athletico Paranaense`/`Atlético-PR`, and keeps
  Atlético-MG, Atlético-PR and Atlético-GO distinct.
- **Dates**: ISO, ISO+time, and DD/MM/YYYY all parse. Rows with `"NA"`
  scores (82 in Brasileirao_Matches.csv) are skipped.
- **FIFA file**: no Flamengo squad is present and Brazilian clubs cap at 20
  players each; searches for Flamengo honestly return zero.
- **Copa do Brasil finals**: the source file has round numbers only, so
  round 8 is treated as the final legs. Libertadores finals use
  `stage == "final"`.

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
