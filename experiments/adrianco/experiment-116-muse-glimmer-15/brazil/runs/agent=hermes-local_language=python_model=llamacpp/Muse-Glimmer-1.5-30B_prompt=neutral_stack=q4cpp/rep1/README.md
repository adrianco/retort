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

## Implementation (Python MCP server)

Run the MCP server (stdio, for Claude Desktop / any MCP client):

    pip install -r requirements.txt
    python server.py            # stdio; or: python server.py --http 127.0.0.1:8000

CLI front-end (no MCP client needed):

    python -m soccer ask "Who won the 2019 Brasileirao?"
    python -m soccer ask "Flamengo vs Fluminense"

Tests (BDD Given/When/Then, synthetic fixtures + real-data acceptance):

    python -m pytest -q

Layout: `soccer/normalize.py` (team/date normalization), `soccer/data.py`
(loads all 6 CSVs, de-duplicates cross-source matches), `soccer/queries.py`
(match/team/player/standings queries + natural-language router answering
the 20+ sample questions), `soccer/formatting.py`, `server.py` (16 MCP
tools, 2 resources, 1 prompt). Notes: rows with `NA` scores in
Brasileirao_Matches.csv (81 in 2022) are unplayed and skipped; the FIFA
file contains no Flamengo/Palmeiras/Corinthians club entries, so club
lookups for those return empty by data, not by code.
