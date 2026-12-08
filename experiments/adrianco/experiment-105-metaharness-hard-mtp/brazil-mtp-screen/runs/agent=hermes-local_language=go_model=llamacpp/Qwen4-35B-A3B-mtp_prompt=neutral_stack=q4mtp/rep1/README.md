# Brazilian Soccer MCP Server

A [Model Context Protocol](https://modelcontextprotocol.io) server that exposes a
knowledge-graph interface over Brazilian soccer data, so an LLM client can answer
natural-language questions about players, teams, matches and competitions.

Written in Go with **zero external dependencies** — the MCP stdio transport
(JSON-RPC 2.0 with `Content-Length` framing), the CSV loading/normalisation layer
and all query/statistics code are implemented on the standard library alone.

Demo / non-commercial use.

## Quick start

```sh
go build -o brazilian-soccer-mcp .
./brazilian-soccer-mcp --data data/kaggle     # serves MCP over stdio
```

Diagnostics go to stderr; stdout carries only protocol traffic. The `--data`
flag is optional: `data/kaggle` is located by walking up from the working
directory when the flag is omitted.

Example client session (framed JSON-RPC 2.0):

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"standings","arguments":{"dataset":"brasileirao","season":2019}}}
```

The reader also accepts bare newline-delimited JSON (no framing) for simple
clients and test harnesses.

## Tools (13)

| Tool | Purpose |
|------|---------|
| `list_datasets` | The six loaded CSV files: ids, coverage, seasons, row counts, caveats |
| `search_matches` | Match search by team/opponent, competition, dataset, season, date range, venue, round, stage |
| `team_stats` | Win/draw/loss record and goals for a club, with per-competition and per-season breakdowns |
| `head_to_head` | Head-to-head record between two clubs, newest meetings first |
| `standings` | League table calculated from match results (single dataset by design) |
| `compare_seasons` | Match counts, average goals, home/away win rates and champions across seasons |
| `dataset_statistics` | Aggregate goals/win-rate statistics, best home/away records, biggest win |
| `biggest_wins` | Largest victories by goal difference |
| `list_teams` | Enumerate clubs in a filtered match set with normalised keys and name variants |
| `search_players` | FIFA player search by name, nationality, club, position/position group, rating |
| `club_players` | Club roster summary: position groups, top players, average ratings |
| `top_players` | Highest-rated players with filters |
| `team_overview` | Cross-file view: match records + FIFA players for one club |

Tool arguments are coerced permissively (numbers may arrive as strings). Tool
failures are reported as MCP results with `isError: true`; protocol problems
(unknown method/tool, malformed JSON) are JSON-RPC errors.

## Architecture

```
main.go               CLI: flags, data-dir resolution, stdio wiring
mcpserver/server.go   JSON-RPC 2.0 loop, Content-Length framing, method dispatch
mcpserver/tools.go    the 13 tool definitions (schemas + argument coercion)
store/load.go         CSV loading (BOM, float goals, NA scores, date formats)
store/normalize.go    team-name normalisation (accents, state suffixes, aliases)
store/matches.go      match search, head-to-head, standings, statistics
store/players.go      FIFA player search, club summaries, position taxonomy
store/types.go        Match / Player / Record / filter and result types
```

After loading, the store is read-only, which makes concurrent queries safe.

### Datasets

| Dataset id | File | Rows | Seasons | Notes |
|------------|------|------|---------|-------|
| `brasileirao` | Brasileirao_Matches.csv | 4,180 | 2012–2022 | 82 rows with unplayed (`NA`) scores |
| `copa_do_brasil` | Brazilian_Cup_Matches.csv | 1,337 | 2012–2021 | rounds 1–8; round 8 = final; 16 `NA` rows |
| `libertadores` | Libertadores_Matches.csv | 1,255 | 2013–2022 | stages incl. group stage → final; 2 `NA` rows |
| `br_football` | BR-Football-Dataset.csv | 10,296 | 2014–2023 | Serie A/B/C + Copa do Brasil; goals stored as floats |
| `historico` | novo_campeonato_brasileiro.csv | 6,886 | 2003–2019 | Brazilian date format; `BH` used for Belo Horizonte instead of `MG` |
| `fifa` | fifa_data.csv | 18,207 players | — | FIFA 19 snapshot, mostly European clubs; UTF-8 BOM |

### Design decisions and data-quality handling

- **No cross-dataset deduplication.** The five match files overlap in coverage
  but disagree on fixtures (e.g. file1 vs BR-Football 2019 share only 4 of 380
  date+team pairs). Every row is kept, tagged with its dataset provenance, and
  queries can restrict to one dataset. Standings/statistics resolve to exactly
  one dataset and refuse to silently mix sources.
- **Nullable scores.** 100 rows carry `NA`/`-` goals. They load with null
  scores, are returned by match search, and are excluded from all
  win/draw/loss and goals statistics (reported via `skipped_no_score` /
  `matches_without_score`).
- **Name normalisation.** Accents are folded (`São Paulo` = `Sao Paulo`), state
  and country suffixes are separated (`Palmeiras-SP`, `Flamengo - RJ`,
  `Nacional (URU)`), generic tokens are dropped, and a small alias table handles
  official long names. Distinct clubs are never merged: Atlético-MG, Atlético-PR
  and Atlético-GO keep separate identities.
- **Recoverable coverage errors.** Asking for a season a dataset does not cover
  (e.g. "Serie A 2023", which resolves to the 2012–2022 file by default)
  returns an error naming the datasets that do cover the season.
- **FIFA snapshot limits.** Flamengo and Palmeiras are absent from the player
  data; club queries for them return an empty result plus an explanatory note
  rather than fabricated players.

## Tests

```sh
go test ./...
```

BDD-style scenarios (Given/When/Then) assert against oracle values computed
directly from the CSVs:

- `store/normalize_test.go` — name normalisation across every naming convention
  in the data.
- `store/load_test.go` — row counts, BOM handling, float goals, NA-score rows.
- `store/matches_test.go` — match search, head-to-head, standings, statistics,
  biggest wins, dataset resolution.
- `store/players_test.go` — player search, position groups, club summaries.
- `store/sample_questions_test.go` — the 25 sample questions from the
  specification, plus the performance and data-coverage success criteria.
- `mcpserver/server_test.go` — protocol framing, handshakes, error codes,
  argument coercion, all 13 tools.
- `main_test.go` — end-to-end subprocess tests: the real binary is built and
  spoken to over stdio (framed and bare-JSON modes).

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