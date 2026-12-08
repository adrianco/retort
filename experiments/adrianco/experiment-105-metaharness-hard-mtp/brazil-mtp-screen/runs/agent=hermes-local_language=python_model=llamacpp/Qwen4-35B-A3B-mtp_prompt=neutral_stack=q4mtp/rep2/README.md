# Brazilian Soccer MCP Server

An MCP (Model Context Protocol) server that exposes a knowledge-graph
interface over Brazilian soccer datasets, so an LLM client can answer
natural-language questions about players, teams, matches and competitions.

Implements the specification in `TASK.md`.

* **Language**: Python 3.10+ — standard library only (no runtime dependencies)
* **Transport**: stdio, newline-delimited JSON-RPC 2.0 (the transport MCP
  specifies for local servers). The official `mcp` SDK is not required.
* **Run**: `python -m soccer_mcp` (add `--check` to verify data loading)
* **Tests**: `python -m pytest` (251 tests, incl. a real subprocess MCP session)

## Datasets (data/kaggle/)

| File | Rows | Coverage | Notes |
|---|---|---|---|
| `Brasileirao_Matches.csv` | 4,180 | Brasileirão 2012–2022 | state-suffixed names, rounds |
| `novo_campeonato_brasileiro.csv` | 6,886 | Brasileirão 2003–2019 | DD/MM/YYYY dates, stadium, winner |
| `Brazilian_Cup_Matches.csv` | 1,337 | Copa do Brasil 2012–2021 | rounds 1–8, many small clubs |
| `Libertadores_Matches.csv` | 1,255 | Libertadores 2013–2022 | stages; some `NA` placeholders |
| `BR-Football-Dataset.csv` | 10,296 | Série A/B/C + Copa do Brasil 2014–2023 | corners, attacks, shots, HT/AT results |
| `fifa_data.csv` | 18,207 | FIFA 19 players | ratings, positions, clubs, nationalities |

### Source-overlap policy

`Brasileirao_Matches.csv` and `novo_campeonato_brasileiro.csv` describe the
**same** Brasileirão matches for 2012–2019 (verified: identical results,
different naming/date formats). The server builds a deduplicated *primary
corpus*: the historical file is kept only for seasons before 2012. The
extended `BR-Football-Dataset.csv` is *opt-in* (`include_extended=true` or a
`serie_*` competition filter) so headline aggregates never double count; it
is also the standings fallback for seasons like 2023 that the native files
lack. Rows with `-` instead of a score (82 in the Brasileirão file, 2 in
Libertadores) are returned by searches but excluded from W/D/L and goals
aggregates, and the exclusion is reported.

## MCP tools

| Tool | Purpose |
|---|---|
| `list_data_sources` | dataset inventory, row counts, seasons, totals |
| `search_matches` | by team/opponent/competition/season/date range/venue/round/stage |
| `head_to_head` | all meetings between two teams + aggregated W/D/L |
| `team_stats` | W/D/L, goals, win rate; season/competition/venue filters; home/away splits |
| `standings` | league table computed from results; champion + inferred relegation zone |
| `league_stats` | average goals, home/away win rates, highest-scoring match |
| `biggest_wins` | matches ranked by goal margin |
| `search_players` | FIFA DB by name/nationality/club/position/rating |
| `player_details` | full profile + cross-file club context when applicable |
| `club_report` | cross-file: match record + competitions + FIFA players for a club |
| `graph_query` | knowledge-graph triples (subject/predicate/object) |
| `graph_summary` | node/edge type counts |

Six CSV resources are also exposed via `resources/list` / `resources/read`.

### Knowledge graph

Built once at startup (~19.4k nodes, ~41k edges):

* nodes: `team`, `club` (FIFA), `player`, `country`, `competition`
* edges: `PLAYS_IN` (team→competition, match counts), `FACED` (team→team,
  both directions, with matches/wins/draws/losses), `PLAYS_FOR`
  (player→club, and player→team when the FIFA club matches a Brazilian
  team), `NATIONALITY` (player→country)

## Normalization

Team names are canonicalized so every variant matches one entity:
`"Palmeiras-SP"` = `"palmeiras"`, `"Grêmio"` = `"Gremio-RS"`,
`"Sport Club Corinthians Paulista"` = `"Corinthians"`,
`"América FC (Minas Gerais)"` = `"America-MG"`, `"Botafogo RJ"` =
`"Botafogo-RJ"`. Ambiguous bases keep their state identity
(`Atlético-MG` ≠ `Atlético-PR` ≠ `Atlético-GO`; `Botafogo-RJ` ≠
`Botafogo-SP`), and look-alike different clubs never merge
(`Goias` ≠ `Atlético-GO`, `Grêmio` ≠ `Grêmio Prudente`). Dates are parsed
in ISO, ISO-with-time and Brazilian (DD/MM/YYYY) formats; `NA`/`-`
placeholders become nulls. All matching is accent- and case-insensitive.

Known data gap (handled gracefully): FIFA 19 had no licences for some
Brazilian clubs, so `Flamengo`/`Palmeiras` have no players in the club
field; `search_players`/`club_report` explain this instead of failing.
Top scorers are not computable — no dataset records individual goalscorers
(`list_data_sources` says so).

## Usage

```bash
# verify the installation (loads all six CSVs, prints a JSON summary)
python -m soccer_mcp --check

# run the stdio MCP server (data dir defaults to ./data/kaggle)
python -m soccer_mcp [--data-dir PATH]
```

Example client session (what an MCP client sends over stdio):

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"demo","version":"0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"standings","arguments":{"season":"2019"}}}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"head_to_head","arguments":{"team_a":"Flamengo","team_b":"Fluminense"}}}
```

`standings` for 2019 returns Flamengo as champion with 90 pts (28W, 6D, 4L),
Santos 2nd and Palmeiras 3rd on 74 pts — matching the specification's
example (tie-breakers: points, wins, goal difference, goals for).

## Tests

```bash
python -m pytest            # 251 tests
python -m pytest --cov=soccer_mcp --cov-report=term-missing
```

* `tests/test_normalize.py` — team-name variants, date formats, doctests
* `tests/test_loader.py` — all six files load, dedup policy, parsing, indexes
* `tests/test_queries.py` — match search, head-to-head, records, standings,
  statistics, players, club reports
* `tests/test_graph.py` — graph building, triple queries, resolution
* `tests/test_mcp_protocol.py` — handshake, tools/list, tools/call, error
  codes, batches, resources, stdio loop, **real subprocess MCP session**,
  and the spec's performance targets (<2s lookups, <5s aggregates)
* `tests/test_bdd_scenarios.py` — the specification's Gherkin scenarios plus
  26 sample questions answered through the tool interface

## Layout

```
soccer_mcp/
  normalize.py   # team-name/date/number normalization
  loader.py      # CSV loading, Match/Player models, dedup + indexes
  queries.py     # query engine (matches, records, standings, stats, players)
  graph.py       # knowledge graph (nodes/edges, triple queries)
  mcp.py         # MCP/JSON-RPC 2.0 protocol layer (stdio)
  server.py      # tool definitions, formatting, CLI
tests/           # pytest suite (BDD-style scenarios included)
data/kaggle/     # the six provided CSV datasets
```

---

## Specification
brazilian-soccer-mcp-guide.md / TASK.md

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