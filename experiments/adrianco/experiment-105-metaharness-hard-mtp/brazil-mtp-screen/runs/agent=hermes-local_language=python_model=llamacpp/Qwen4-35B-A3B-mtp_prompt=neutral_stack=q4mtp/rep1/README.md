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

# Implementation: Brazilian Soccer MCP Server

An MCP (Model Context Protocol) server that exposes the datasets above as a
knowledge-graph interface for natural-language queries about Brazilian club
football: players, teams, matches and competitions. Built with the official
Python MCP SDK (`mcp` >= 2.x, `MCPServer` API) — stdio transport by default.

## Run

```bash
python -m venv venv && venv/bin/pip install -r requirements.txt
venv/bin/python -m soccer_mcp          # MCP server on stdio
# or, after `pip install -e .`:  brazilian-soccer-mcp
```

Point any MCP client at `venv/bin/python -m soccer_mcp` (cwd = repo root, or
set `BRAZILIAN_SOCCER_DATA_DIR`).

## Tests

```bash
venv/bin/python -m pytest              # 260 tests, ~3s
```

BDD-style (Given/When/Then) coverage per TASK.md capability:
`tests/test_normalization.py` (name/date/competition normalisation,
state-qualified clubs), `test_data_store.py` (loading, NA handling, indexes),
`test_match_queries.py`, `test_team_queries.py` (incl. an independent
recomputation of Corinthians' 2022 home record straight from the raw CSV),
`test_player_queries.py`, `test_competition_queries.py` (2019 champion =
Flamengo, 90 pts), `test_statistics.py`, `test_knowledge_graph.py`,
`test_nl_queries.py` (the spec's sample questions), `test_mcp_protocol.py`
(in-process + real stdio subprocess JSON-RPC roundtrip), `test_performance.py`
(< 2s simple lookups, < 5s aggregates).

## Layout

| Module | Responsibility |
|---|---|
| `soccer_mcp/normalization.py` | Team-name parsing (state suffixes, accents, official names), canonical team registry, competition normalisation, derby definitions, date/goal parsing |
| `soccer_mcp/data_store.py` | Loads the 6 CSVs once; `Match`/`Player` models; team/season/competition/nationality/club indexes |
| `soccer_mcp/knowledge_graph.py` | Nodes (`team:`/`competition:`/`player:`) and edges (`PLAYED_IN`, `RIVAL_OF`, `PLAYS_FOR`) with adjacency traversal |
| `soccer_mcp/queries.py` | Pure query engine: match search, head-to-head, records, standings, summaries, rankings, player queries, derbies, dataset overview |
| `soccer_mcp/nl_query.py` | Rule-based natural-language router (`ask` tool): ~20 ordered intents over the same query engine |
| `soccer_mcp/server.py` | MCP server: 17 tools (incl. `ask`); JSON payloads; errors returned as candidate lists so LLM clients can self-correct |

## Tools

`dataset_overview`, `search_matches`, `head_to_head`, `get_last_match`,
`get_team_record`, `team_network`, `get_standings`, `competition_summary`,
`teams_by_goals`, `biggest_wins`, `record_rankings`, `season_comparison`,
`derby_matches`, `search_players`, `get_player`,
`players_at_brazilian_clubs`, `ask`.

## Data-quality decisions

- **Source of truth per Brasileirão season** (files overlap): 2003–2011 →
  `novo_campeonato_brasileiro.csv`, 2012–2022 → `Brasileirao_Matches.csv`,
  2023 → `BR-Football-Dataset.csv` (Serie A rows). Cross-file duplicates are
  de-duplicated per (competition, season); pass `source=` to inspect one raw
  file. `BR-Football-Dataset.csv` uniquely covers Série B/C.
- **Unrecorded results**: 100 rows carry `NA`/`-` goals; they are kept but
  excluded from standings/aggregates and reported separately.
- **Team names**: normalised across files (suffixes, accents, long official
  names). Distinct clubs sharing a base name stay apart by state
  (Botafogo-PB/RJ/SP, Santos-AP/SP, Operário-MS/MT/PR, Bragantino-PA/SP);
  bare names refer to the main club. Genuinely ambiguous names ("Atlético",
  "América") return candidate lists instead of guessing.
- **Corrupted rows**: 2 source rows list Bragantino-PA against itself; they
  are excluded from all queries and counted in `dataset_overview`.
- **FIFA v19 licensing gaps**: unlicensed Brazilian clubs (Flamengo,
  Palmeiras, Corinthians, São Paulo, …) are absent from the player dataset;
  answers say so explicitly rather than returning nothing.
- **No player-level top scorers**: the datasets contain no goal-scorer data;
  the server states this limitation instead of fabricating rankings.
