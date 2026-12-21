# Architecture summary — brazilian-soccer-mcp (python, q4cpp / Muse-Glimmer-1.5-30B, rep1)

> The `run-summary` skill was not invocable in this environment; this is a concise
> hand-written stand-in covering modules, interfaces, and flow.

## Package layout — `brazil_soccer/`

| Module | LOC | Responsibility |
|--------|-----|----------------|
| `normalize.py` | 215 | Team-name canonicalization (`TeamNormalizer`, accent-folding `fold`, state-suffix handling, alias tables), multi-format date parsing (`parse_date`), `to_int`, `competition_family`. |
| `data.py` | 333 | Loads the 6 Kaggle CSVs into unified `Match`/`Player` dataclasses; per-file loaders; cross-file dedup (team-pair + score within ±4-day window); `SoccerData` facade with display-name resolution and `competitions()`. |
| `queries.py` | 329 | Query layer over `SoccerData`: `search_matches`, `head_to_head`, `last_match_between`, `team_stats`, `team_competitions`, `standings`, `competition_stats`, `best_record`, `most_goals_team`, `finals`, `derbies`, `season_comparison`, `search_players`, `top_players`, `players_by_position_group`. Each returns a JSON-serializable dict + human-readable `text`. |
| `nl.py` | 157 | Deterministic, dependency-free NL intent parser `answer_question(data, question)` routing the spec's sample questions to the query layer; help text on unknown questions. |
| `server.py` | 224 | MCP server. `_tools()` registers 17 tools, all dispatched through `call_tool`. `run_sdk` uses FastMCP when `mcp` is importable; `run_stdio_fallback` is a hand-rolled JSON-RPC-over-stdio implementation (initialize/tools/list/tools/call/ping/prompts/list) for zero-dependency operation. `tool_schemas()` emits inputSchema for each tool. |

## Flow

`server.main()` → `SoccerData.load(BRAZIL_DATA_DIR or data/kaggle)` → build normalizer from a pre-scan of raw names → load + dedup matches, load players → serve via FastMCP or stdio fallback. Every tool call funnels through `call_tool(data, name, args)` → a `queries.*` function (or `nl.answer_question`), which returns `{..., "text": ...}` wrapped by `_result` into MCP content.

## Tests — `tests/`

`conftest.py` provides a session-scoped `data` fixture (loads `data/kaggle`). Five BDD-style suites: `test_data` (load/normalize/dedup), `test_matches` (search/h2h/finals/variants), `test_stats` (standings/competition stats/derbies), `test_players` (name/nationality/club/position/rating filters), `test_nl_and_server` (NL intents + MCP dispatch/schemas/stdio protocol). 37 test functions; `test_sample_questions` is parametrized over the spec's sample questions, expanding to 58 passing tests total.

## Notable design points

- Standings reproduce the spec's 2019 Brasileirão example exactly (Flamengo 90 pts, 28W-6D-4L) — asserted in `test_stats.py`.
- Competition-family mapping unifies Serie A / Brasileirão records that live in different files while keeping Série B/C distinct.
- Documented data limitations: FIFA file has no Flamengo squad; Copa do Brasil finals are identified heuristically by round 8 (source has no stage column); 82 "NA"-score rows are skipped at load.
