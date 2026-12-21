# Evaluation: agent=hermes-local language=python model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 58 passed / 0 failed / 0 skipped (58 effective)
- **Build:** pass — from stored scores (`defect_rate=1.0`), not re-run
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 3 info)

Scores read from `{run_dir}/scores.json` (inline gate; run not yet in `retort.db`):
`test_coverage=0.91`, `defect_rate=1.0`, `code_quality=0.8333`, `maintainability=0.6596`,
`idiomatic=0.72`, `token_efficiency=0.0075`. No build/test/lint was re-run.

## Requirements

Pinned checklist from `brazil/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `server.py:28` `_tools()` (17 tools), `:118` `run_sdk` FastMCP, `:167` `run_stdio_fallback`, `:101` `tool_schemas` |
| R2 | Loads provided datasets in `data/kaggle/` | ✓ implemented | `data.py:276` `SoccerData.load` reads all 6 CSVs; `tests/test_data.py:10` `test_all_six_files_load` |
| R3 | Match query: by team (home/away/either) | ✓ implemented | `queries.py:70` `search_matches(team=...)` via `_matches`→`Match.involves`; `tests/test_matches.py:46` |
| R4 | Match query: date range / season | ✓ implemented | `queries.py:70` `date_from/date_to/season`; `tests/test_matches.py:46,52` |
| R5 | Match query: competition filter (3 comps) | ✓ implemented | `queries.py:37` `_family_of_filter` + `normalize.py:202` `competition_family`; all three comps loaded in `data.py:23` |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `queries.py:112` `team_stats`; `tests/test_matches.py:32` `test_team_stats_home_2022` |
| R7 | Player search by name | ✓ implemented | `queries.py:297` `search_players(name=...)`; `tests/test_players.py:11` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `queries.py:297` `nationality/club/min_overall`; `tests/test_players.py:19,31,50` |
| R9 | Standings calculated from matches | ✓ implemented | `queries.py:148` `standings`; `tests/test_stats.py:12` reproduces spec's 2019 example exactly |
| R10 | Aggregate statistics | ✓ implemented | `queries.py:187` `competition_stats` (avg goals, home-win rate, biggest wins); `tests/test_stats.py:29` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.py:83` `head_to_head`; `tests/test_matches.py:12` `test_head_to_head_fla_flu` |
| R12 | Automated tests covering queries | ✓ implemented | 37 test fns across 5 suites, 58 effective tests; `test_coverage=0.91 > 0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology and adds no checkable instruction (P-list empty).

## Build & Test

Not re-run — stored scores used per the skill (duplication avoidance):

```text
scores.json: defect_rate=1.0  => build + tests succeeded
scores.json: test_coverage=0.91
agent stdout: "58 passed in ~1s; data load takes 0.62s"
```

Skip scan (all languages patterns, `tests/`): 0 matches — no `pytest.skip` / `xfail` / `unittest.skip`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, `brazil_soccer/`) | 1270 |
| Lines of code (tests) | 351 |
| Python files (source + tests) | 12 |
| Dependencies (runtime) | 1 (`mcp>=1.0,<2.0`); stdlib-only data/query layer |
| Tests total | 58 (37 fns; `test_sample_questions` parametrized) |
| Tests effective (passed+failed) | 58 |
| Skip ratio | 0% |
| Build | pass (defect_rate=1.0) |

## Findings

All 5 findings are low/info — no requirement failures, no skipped tests, no build/test failures.

1. [low] Copa do Brasil finals identified heuristically by `round==8` — `queries.py:257`
2. [low] Cross-file dedup ±4-day window could drop a genuine same-score rematch — `data.py:260`
3. [info] FIFA dataset has no Flamengo squad; some club player queries return 0 (tested) — `tests/test_players.py:37`
4. [info] 82 "NA"-score match rows skipped at load (documented) — `data.py:149`
5. [info] Beyond spec: 17 MCP tools, NL front door, zero-dependency stdio fallback — `server.py:28,167`, `nl.py`

## Reproduce

```bash
cd "experiments/adrianco/experiment-118-muse-brazil-long/brazil/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
grep -rEc "def test_" tests/*.py                  # test function count
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/ --include="*.py" | wc -l   # = 0
# optional re-verify (one command, builds + tests):
#   python -m pytest tests/ -q
```
