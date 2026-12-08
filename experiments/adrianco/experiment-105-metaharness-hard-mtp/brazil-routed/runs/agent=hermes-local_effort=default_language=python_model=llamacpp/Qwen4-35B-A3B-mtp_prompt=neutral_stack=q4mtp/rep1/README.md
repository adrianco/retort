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

---

# Implementation

An MCP (Model Context Protocol) server that answers natural-language questions
about Brazilian soccer — players, teams, matches, competitions and statistics —
built on the six datasets above. Demo/non-commercial use.

## Quick start

```bash
# dependencies (mcp>=2.0; pytest for the test suite)
venv/bin/pip install -r requirements.txt

# run the MCP server over stdio (the default MCP transport)
venv/bin/python -m brazilian_soccer_mcp
# or: venv/bin/python -m brazilian_soccer_mcp streamable-http | sse

# answer 25 sample questions end-to-end (doubles as an integration check)
venv/bin/python -m brazilian_soccer_mcp.demo

# run the test suite
venv/bin/python -m pytest
```

## Architecture

```
brazilian_soccer_mcp/
├── normalize.py   # accent/punctuation folding, team-name aliases, UF/country
│                  # qualifiers, date parsing, competition registry, rivalries
├── models.py      # Match / Player / SkippedRow dataclasses
├── loaders.py     # one tolerant loader per CSV + cross-source deduplication
├── store.py       # SoccerStore: the in-memory query engine (all tools sit on it)
├── server.py      # MCP server: 21 tools, 3 resources, 1 prompt (mcp SDK v2)
├── demo.py        # SAMPLE_QUESTIONS demonstration script
└── __main__.py    # python -m entry point
tests/             # 140+ pytest tests incl. end-to-end MCP client tests
```

Design notes:

- **Team-name normalisation.** Every raw team spelling ("Palmeiras-SP",
  "Sociedade Esportiva Palmeiras", "Vasco Da Gama RJ", "América FC (Minas
  Gerais)") folds to one canonical label via an accent/punctuation-insensitive
  key plus a curated alias table. State/country qualifiers distinguish clubs
  that share a base name ("Botafogo" = RJ club by default, "Botafogo (PB)" the
  Paraíba club; Paraguayan "Guaraní (PAR)" never collapses onto Brazilian
  "Guarani"). Ambiguous queries return candidate lists; unknown names return
  suggestions.
- **Cross-source deduplication.** The five match files overlap heavily (the
  same 2012-2019 Série A season appears in three files with different team
  spellings and dates sometimes a day apart). Loading deduplicates in two
  passes: exact key (date + canonical teams + score) then a fuzzy pass merging
  identical fixtures within ±2 days. ~24k raw rows become ~17.1k unique
  matches.
- **League tables are computed, with an authoritative source per season.**
  Seasons 2012-2022 come from Brasileirao_Matches.csv (3 points per win);
  rows with `NA` goals (the truncated 2022 season) are backfilled from
  BR-Football-Dataset.csv where the fixture can be matched. The 2023 season
  exists only in BR-Football-Dataset.csv and the response says so. The
  `novo_campeonato_brasileiro.csv` Vencedor column is cross-checked against
  parsed scores on every load (0 mismatches in 6,886 rows).
- **Honest data limits.** The datasets contain no individual goal-scorer
  data, so "top scorers" is only answerable at team level. Cup finals whose
  aggregate is level (2015, 2017 Copa do Brasil) report `winner: null` with a
  note instead of guessing. The FIFA snapshot contains no Flamengo/Palmeiras/
  São Paulo/Vasco/Corinthians players, so player-club queries for those clubs
  return well-formed empty results.

## MCP surface

Tools (all return JSON; domain problems come back as `{"error": ...,
"suggestions"/"candidates": ...}` payloads so the LLM can retry):

| Category | Tools |
|---|---|
| Metadata | `list_datasets`, `list_competitions`, `competition_info` |
| Matches | `search_matches`, `head_to_head`, `team_record`, `list_teams`, `team_competitions` |
| Competitions | `league_table`, `season_summary`, `compare_seasons`, `find_finals` |
| Statistics | `goal_statistics`, `biggest_wins`, `best_records` |
| Players | `search_players`, `get_player`, `top_players`, `players_at_brazilian_clubs` |
| Rivalries | `list_rivalries`, `derby_matches` |

Resources: `brasileirao://datasets`, `brasileirao://teams`,
`brasileirao://rivalries`. Prompt: `answer_brazilian_soccer_question`.

## Verified against football history

Computed tables match the historical record: 2019 champion Flamengo (90 pts,
28W 6D 4L), 2020 Flamengo (71), 2021 Atlético-MG (84), 2022 Palmeiras (69);
Libertadores finals 2014 San Lorenzo, 2015 River Plate, 2017 Grêmio, 2018
River Plate, 2019 Flamengo, 2020 Palmeiras; Copa do Brasil 2013 Flamengo,
2014 Atlético-MG, 2018 Cruzeiro, 2019 Atlético-PR, 2020 Palmeiras. Palmeiras
correctly absent from the 2013 Série A (they won the 2013 Série B).

## Tests

`venv/bin/python -m pytest` runs ~140 tests:

- `tests/test_normalize.py` — folding, aliases, qualifiers, date parsing
- `tests/test_loaders.py` — per-file parsing quirks (float goals, `NA`
  scores, CRLF, Brazilian dates), dedup counts, Vencedor consistency
- `tests/test_store.py` — ground-truth query results and error payloads
- `tests/test_server.py` — end-to-end MCP tests via the SDK's in-process
  client (tool listing/calling, resources, prompts)
- `tests/test_bdd_scenarios.py` — the spec's Gherkin scenarios and sample
  question tables, plus performance criteria