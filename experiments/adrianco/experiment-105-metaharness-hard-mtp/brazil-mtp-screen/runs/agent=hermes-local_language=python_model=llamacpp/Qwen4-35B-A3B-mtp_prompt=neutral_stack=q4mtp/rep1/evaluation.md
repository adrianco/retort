# Evaluation: brazilian-soccer-mcp (Qwen4-35B-A3B-mtp, q4mtp) · rep 1

## Summary

- **Factors:** language=python, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 260 passed / 0 failed / 0 skipped (260 effective) — per agent log, corroborated by stored scores
- **Build:** pass — `test_coverage=0.95`, `defect_rate=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.83`, `idiomatic=0.85` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 6 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 4 info)

Mechanical scores come from `scores.json` (inline gate during `retort run`); build/test/lint
were NOT re-run, per skill guidance.

## Requirements

Pinned checklist from `brazil-mtp-screen/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `soccer_mcp/server.py:49` `create_server()` + 17 `@server.tool()` defs over `MCPServer`; `tests/test_mcp_protocol.py` (in-process + stdio JSON-RPC) |
| R2 | Loads provided data/kaggle CSVs | ✓ implemented | `soccer_mcp/data_store.py:211-216` loads all 6 CSVs; `data/kaggle/` present |
| R3 | Match query by team (home/away/either) | ✓ implemented | `queries.search_matches` (team/home_team/away_team, venue) `soccer_mcp/server.py:82` |
| R4 | Match filter by date range / season | ✓ implemented | `search_matches` season, date_from/date_to `soccer_mcp/queries.py:308` |
| R5 | Match filter by competition | ✓ implemented | `_resolve_competition` `soccer_mcp/queries.py:101`; spans all competition datasets |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `queries.get_team_record` `soccer_mcp/queries.py:444`; `tests/test_team_queries.py` |
| R7 | Player search by name | ✓ implemented | `queries.get_player` `soccer_mcp/queries.py:922`; `tests/test_player_queries.py` |
| R8 | Player filter by nationality/club with ratings | ✓ implemented | `queries.search_players` `soccer_mcp/queries.py:834` |
| R9 | Season standings computed from matches | ✓ implemented | `queries.standings` `soccer_mcp/queries.py:545` (3 pts/win, champion+relegation); `tests/test_competition_queries.py` |
| R10 | Aggregate statistics | ✓ implemented | `competition_summary`/`biggest_wins`/`record_rankings`/`season_comparison` `soccer_mcp/queries.py:632-814`; `tests/test_statistics.py` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.head_to_head` `soccer_mcp/queries.py:349` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 12 test files, 260 tests; `test_coverage=0.95` > 0 |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology (no checkable `P*` instructions).

## Build & Test

Scores read from `scores.json` (not re-run):

```text
test_coverage   = 0.95   (tests executed; build + suite pass, ~95% line coverage)
defect_rate     = 1.0    (build + test succeeded)
code_quality    = 0.833
idiomatic       = 0.85
maintainability = 0.582
```

Agent log (`_agent_stdout.log`): "260 tests, all passing in ~2.8s"; `pip install -e .`
verified; `python -m soccer_mcp` runs the server (17 tools, stdio). No skipped/xfail tests
(`grep` over `tests/` = 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, soccer_mcp/) | 3,267 |
| Lines of code (tests/) | 1,575 |
| Files (excl. .git/__pycache__/egg-info) | 43 |
| Dependencies (requirements.txt) | 2 (`mcp>=2.0`, `pytest>=8`) |
| Tests total | 260 |
| Tests effective | 260 |
| Skip ratio | 0% |
| API calls (agent) | 135 |
| Tokens (in/out) | 17.95M in / 230.8K out |

## Findings

Top items (full list in `findings.jsonl` — 2 low, 4 info, no high/critical):

1. [low] queries.py is a single 1104-line module (maintainability=0.58)
2. [low] normalization.py (609) and nl_query.py (570) are large single modules
3. [info] Natural-language `ask` tool beyond the typed-tool spec
4. [info] Knowledge graph with typed edges (PLAYED_IN/RIVAL_OF/PLAYS_FOR)
5. [info] Data-quality fixes: corrupted self-play rows excluded, state-suffix disambiguation

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-mtp-screen/runs/agent=hermes-local_language=python_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored mechanical scores (not re-run)
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/ --include="*.py" | wc -l   # -> 0
grep -rc "def test_" tests/*.py                   # 260 tests across 12 files
# To actually run (optional, not part of scoring): pip install -e . && pytest -q
```
