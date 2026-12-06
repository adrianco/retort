# Brazilian Soccer MCP Server

An MCP (Model Context Protocol) server that exposes a knowledge-graph style
query interface over the Brazilian soccer datasets in `data/kaggle/`, so an
LLM can answer natural-language questions about players, teams, matches and
competitions. Implemented per `TASK.md` (== `brazilian-soccer-mcp-guide.md`).

## What was built

```
soccer_mcp/
  __init__.py    package metadata
  normalize.py   team-name canonicalisation (accents, state suffixes, aliases,
                 ambiguity rules) + multi-format date parsing + position/height/weight helpers
  data_store.py  loads and indexes all six CSVs into one Match/Player model,
                 with cross-source de-duplication via "primary" record flags
  queries.py     the query engine: match, team, player, competition and
                 statistical queries (pure functions over the DataStore)
  server.py      the MCP server (official SDK, mcp v2 MCPServer) with 17 tools
  __main__.py    `python -m soccer_mcp` entry point (stdio transport)
tests/           118 BDD/Gherkin-style pytest tests (see below)
conftest.py      shared session-scoped dataset fixture
```

### Data handling

- All 6 CSV files load (23,954 matches + 18,207 players), UTF-8/BOM safe.
- Team names are normalised so "Palmeiras", "Palmeiras-SP" and
  "SE Palmeiras" all match; accents are stripped ("São Paulo" = "Sao Paulo");
  full names and aliases are mapped ("Sport Club Corinthians Paulista" ->
  corinthians, "Vasco da Gama" -> vasco, "América FC (Minas Gerais)" ->
  america mg). Ambiguous bases keep their state ("Flamengo-RJ" vs
  "Flamengo do Piauí-PI", "Santos-SP" vs "Santos-AP" stay distinct).
- Dates parse from ISO, ISO-with-time and Brazilian DD/MM/YYYY formats.
- Overlapping datasets (e.g. the dedicated Brasileirão file and the
  2003-2019 historical file) are de-duplicated: every match carries a
  `primary` flag and aggregate statistics use only authoritative records,
  so e.g. the 2019 Brasileirão standings come out at exactly 380 matches
  with Flamengo champion on 90 points (28W 6D 4L) — matching the spec's
  example.

### MCP tools (17)

| Category | Tools |
|----------|-------|
| Matches | `search_matches`, `head_to_head`, `last_match_between`, `derby_matches`, `competition_finals` |
| Teams | `team_record`, `team_competitions`, `top_scorer_team` |
| Competitions | `standings`, `compare_seasons` |
| Statistics | `average_goals`, `biggest_wins`, `best_team_records` |
| Players | `search_players`, `top_players`, `club_player_summary` |
| Meta | `dataset_overview` |

Notes on the data: individual scorers are not recorded in any source, so
`top_scorer_team` ranks teams by goals scored. Copa do Brasil rounds are
numbered 1-8 (round 8 = final); Libertadores finals use `stage == "final"`.
The FIFA snapshot contains no Flamengo/Palmeiras players, so club-player
queries for those clubs correctly return nothing (tests use Grêmio etc.).

## Running

```bash
python -m venv venv && venv/bin/pip install -r requirements.txt
venv/bin/python -m soccer_mcp        # stdio transport
```

Example MCP client config:

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/path/to/venv/bin/python",
      "args": ["-m", "soccer_mcp"],
      "cwd": "/path/to/repo"
    }
  }
}
```

## Testing

```bash
venv/bin/python -m pytest            # 118 tests
```

BDD-style tests (Given/When/Then scenarios from the specification) cover:

- `tests/test_normalize.py` — name variants, accents, ambiguity, date formats
- `tests/test_data_store.py` — all six files loadable, counts, dedup/primary flags
- `tests/test_match_queries.py` — team/opponent/competition/season/date searches,
  head-to-head, last match, derbies, competition finals
- `tests/test_team_queries.py` — records (incl. home/away venue), competitions,
  top-scoring teams
- `tests/test_player_queries.py` — name/nationality/club/position filters,
  top players, per-club summaries
- `tests/test_competition_queries.py` — 2019 standings (Flamengo 90 pts),
  historical + 2023 seasons, season comparison
- `tests/test_statistics.py` — averages, biggest wins, best home/away records,
  cross-file (player + match) queries
- `tests/test_server.py` — tool registration, direct invocation, full
  in-memory protocol round-trip, stdio-level performance criteria
  (simple lookups < 2 s, aggregates < 5 s) and 20+ sample questions
  answered end to end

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