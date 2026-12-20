# Evaluation: brazilian-soccer-mcp · Muse-Glimmer-1.5-30B / q4cpp / neutral · rep 1

## Summary

- **Factors:** language=python, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, stack=q4cpp, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 48 passed / 0 failed / 0 skipped (48 effective) — `defect_rate=1.0`, `test_coverage=0.82` (coverage fraction) from `scores.json`
- **Build:** pass — import/collection clean (not re-run; `defect_rate=1.0`)
- **Lint:** pass — `code_quality=0.83` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `server.py:25` `FastMCP("brazilian-soccer")`, 16 `@mcp.tool`, 2 `@mcp.resource`, 1 `@mcp.prompt` |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `soccer/data.py:145` `_LOADERS` reads all 6 CSVs; `tests/test_real_data.py:18` asserts all files load (fifa 18207 rows) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `soccer/queries.py:29` `search_matches` team/home_team/away_team keys; `test_soccer.py:107` |
| R4 | Filter by date range and/or season | ✓ implemented | `queries.py:51-56` season + start/end date filter; `test_soccer.py:107-110` |
| R5 | Filter by competition (Bras./Copa/Lib.) | ✓ implemented | `queries.py:49` competition filter; loaders tag `Brasileirao`/`Copa do Brasil`/`Libertadores` (`data.py:58-95`) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `queries.py:86` `team_stats` (wins/draws/losses/goals_for/against/points); `test_soccer.py:113` |
| R7 | Player search by name | ✓ implemented | `queries.py:237` `search_players(name=...)`; `test_soccer.py:148` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `queries.py:244-254` nationality/club filters, `Player.overall`; `test_real_data.py:58` |
| R9 | Season standings computed from matches | ✓ implemented | `queries.py:129` `standings` aggregates points from results; `test_real_data.py:29` 2019 Flamengo 90 pts / 38 matches |
| R10 | Aggregate stats (avg goals, biggest wins) | ✓ implemented | `queries.py:163` `competition_averages`, `queries.py:155` `biggest_wins`; `test_soccer.py:127-132` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.py:61` `head_to_head` (a_wins/b_wins/draws); `test_soccer.py:99`, `test_real_data.py:38` |
| R12 | Automated tests covering queries | ✓ implemented | 48 tests across `tests/test_soccer.py` + `tests/test_real_data.py`; `test_coverage=0.82 > 0`, all pass |

No requirement is stubbed; each cited function has executed test coverage against both synthetic fixtures and the real shipped CSVs.

## Build & Test

Not re-run — stored mechanical scores used per the evaluate-run contract.

```text
scores.json
{"code_quality": 0.833, "token_efficiency": 0.0081, "test_coverage": 0.82,
 "defect_rate": 1.0, "maintainability": 0.640, "idiomatic": 0.7}
```

```text
agent-reported (_agent_stdout.log): "Done. All 48 tests pass."
Skip scan (grep pytest.skip/mark.skip/xfail/skipif in tests/): 0 matches
Test functions: tests/test_soccer.py=14, tests/test_real_data.py=7 (incl. parametrize -> 48 effective)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: server.py + soccer/) | 1103 |
| Lines of code (tests) | 258 |
| Source files (.py) | 10 |
| Dependencies (runtime) | 1 (`mcp>=1.0,<2`); dev: pytest, pytest-cov |
| Tests total | 48 |
| Tests effective | 48 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; defect_rate=1.0) |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] NL router branch conditions mix `and`/`or` without parentheses — `soccer/queries.py:313,328` (can misroute uncommon phrasings; spec sample questions are tested)
2. [low] Ternary precedence in most-goals default season — `soccer/queries.py:330`
3. [info] Line coverage 82% leaves `answer_question` router branches unexercised — `soccer/queries.py:302-363`
4. [info] Beyond spec: 16 tools + 2 resources + 1 prompt + standalone CLI — `server.py`, `soccer/__main__.py`

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/brazil/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat ../../../../REQUIREMENTS.json                 # pinned R1-R12 checklist
grep -rEn "pytest\.skip|@pytest\.mark\.skip|xfail|skipif" tests/   # skip scan -> 0
# optional independent check (NOT run here, per no-re-run contract):
# python -m pytest -q
```
