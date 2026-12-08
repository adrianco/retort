# Evaluation: Qwen4-35B-A3B-mtp · python · neutral · stack=q4mtp · rep 2

## Summary

- **Factors:** language=python, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** ~251 collected, pass (0 skipped; 153 `test_` functions, parametrized) — test_coverage=0.97, defect_rate=1.0 (from scores.json)
- **Build:** pass — not re-run (defect_rate=1.0 ⇒ build+test succeeded)
- **Lint:** pass — code_quality=0.8333 (from scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

All 12 pinned requirements (REQUIREMENTS.json) are implemented and exercised by tests. The
neutral prompt adds no checkable instructions, so there are no `P*` requirements. Scores were
read from `scores.json` (inline gate output); the build/test/lint toolchain was not re-run per
the skill's "don't re-run" rule.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `soccer_mcp/mcp.py:85 Server`, `server.py:build_server` registers 12 tools + 6 resources (JSON-RPC 2.0 stdio) |
| R2 | Load provided datasets in data/kaggle/ | ✓ implemented | `loader.py:178 _read_csv`, `DEFAULT_DATA_DIR=data/kaggle`; reads all 6 CSVs |
| R3 | Match query by team (home/away/either) | ✓ implemented | `queries.py:91 iter_matches` + `server.py:_tool_search_matches` (venue=home/away) |
| R4 | Filter by date range and/or season | ✓ implemented | `search_matches` args `season`/`date_from`/`date_to` in `server.py:139` |
| R5 | Filter by competition | ✓ implemented | `queries.py:48 _competition_filter` enum brasileirao/copa_do_brasil/libertadores/serie_* |
| R6 | Team match history W/L/D + goals | ✓ implemented | `queries.py:289 team_record` (home/away splits) via `_tool_team_stats` |
| R7 | Player search by name | ✓ implemented | `queries.py:590 search_players(name=...)` via `_tool_search_players` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `search_players(nationality, club, position, min/max_overall)`; returns `p.summary()` with overall/potential |
| R9 | Season standings computed from matches | ✓ implemented | `queries.py:377 standings`; computed, matches spec example (2019 Flamengo 90 pts) |
| R10 | Aggregate stats | ✓ implemented | `queries.py:484 league_stats`, `553 biggest_wins` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.py:187 head_to_head` via `_tool_head_to_head` (team_a/team_b required) |
| R12 | Automated tests covering queries | ✓ implemented | 6 test files, 153 `test_` fns; test_coverage=0.97 (>0), 0 skips |

## Build & Test

```text
# Not re-run — scores read from scores.json (inline eval gate)
test_coverage = 0.97   # tests executed; ~97% coverage/pass
defect_rate   = 1.0    # build + tests succeeded
code_quality  = 0.8333
```

Agent's own report (`_agent_stdout.log`): "251 tests pass (94% coverage) … live piped stdio
session confirmed: initialize → tools/list → tools/call all correct". Consistent with the
stored scores.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .py) | 4,232 |
| Source LOC (soccer_mcp/) | ~2,560 |
| Files (excl. data/, artifacts) | 31 |
| Dependencies (runtime) | 0 (stdlib only) |
| Test functions (`def test_`) | 153 |
| Tests skipped | 0 |
| Skip ratio | 0% |
| code_quality | 0.8333 |
| maintainability | 0.6032 |
| idiomatic | 0.72 |
| token_efficiency | 0.0104 |

## Findings

Top items (full list in `findings.jsonl`):

1. [low] Two large single-file modules (server.py 780, queries.py 748) — maintainability=0.60
2. [info] Knowledge-graph layer beyond spec (graph.py)
3. [info] Deliberate dedup of overlapping Brasileirão CSVs to avoid double-counting
4. [info] Graceful handling of data gaps (unlicensed players, relegation/top-scorers)

No requirement_missing, build_failure, test_failure, or skipped_test findings.

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-mtp-screen/runs/agent=hermes-local_language=python_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep2"
cat scores.json                                   # stored mechanical scores (no re-run)
grep -rnE "pytest\.skip|xfail" tests/             # 0 skips
grep -nE '^\s*def ' soccer_mcp/queries.py         # query functions (R3-R11)
grep -nE 'server.add_tool' soccer_mcp/server.py   # 12 registered tools (R1)
# Optional full re-run: python -m pytest   /   python -m soccer_mcp --check
```
