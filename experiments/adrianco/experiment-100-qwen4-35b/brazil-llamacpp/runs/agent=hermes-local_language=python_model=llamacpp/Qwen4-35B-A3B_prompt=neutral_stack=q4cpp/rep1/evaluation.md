# Evaluation: agent=hermes-local language=python model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=python, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 110 test functions / 0 failed / 0 skipped (110 effective) — `test_coverage=0.98`, `defect_rate=1.0` from `scores.json`
- **Build:** pass — package builds (egg-info present); import + test collection succeeded (not re-run; cited from stored scores)
- **Lint:** n/a — `code_quality=0.8333` from `scores.json`
- **Architecture:** `run-summary` not invokable in this harness; inline note below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `soccer_mcp/server.py:39` `create_server` + 17 `@server.tool()`; `tests/test_server.py` covers `list_tools`/`call_tool`/round-trip (server.py 85 lines + test_server.py 166 lines executed per `.coverage`) |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `soccer_mcp/data_store.py:34` `DATA_DIR=.../data/kaggle`; loads all 6 CSVs (all present in `data/kaggle/`) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `queries.py:44` `_team_filter`, `search_matches(team=...)` |
| R4 | Match query by date range / season | ✓ implemented | `queries.py:74` `_date_filter`; `search_matches` `season`/`date_from`/`date_to` |
| R5 | Match query by competition | ✓ implemented | `queries.py:93` `_competition_filter` (Brasileirao/Copa do Brasil/Libertadores + aliases) |
| R6 | Team record W/L/D + goals for/against | ✓ implemented | `queries.py:330` `team_record` → `_record_for` (`queries.py:299`) |
| R7 | Player search by name | ✓ implemented | `queries.py:605` `search_players(name=...)` token-subset match |
| R8 | Player filter nationality/club + ratings | ✓ implemented | `queries.py:605` `search_players` nationality/club filters; `_player_public` returns `overall`/`potential` |
| R9 | Season standings computed from matches | ✓ implemented | `queries.py:413` `standings` computes points (3/1/0) from results, sorts by pts/GD |
| R10 | Aggregate statistics | ✓ implemented | `queries.py:493` `average_goals`, `:525` `biggest_wins`, `:553` `best_team_records` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.py:185` `head_to_head` with W/D/L summary |
| R12 | Automated tests covering queries | ✓ implemented | 8 test modules, 110 test functions; `test_coverage=0.98` (tests executed, 0 skips) |

No requirement is missing or partial. Several capabilities exceed the spec (see Findings: derbies, finals, last-match-between, season compare, best venue records, dataset overview).

## Build & Test

Build and tests were **not re-run** — scores are read from `scores.json` (inline gate output), per the evaluate-run skill.

```text
scores.json
test_coverage = 0.98   # build + tests executed; coverage 98%
defect_rate   = 1.0    # build + test succeeded
code_quality  = 0.8333
maintainability = 0.6490
idiomatic     = 0.74
token_efficiency = 0.0085
```

```text
Coverage DB (.coverage) measured files in scorer work dir
~/.retort/work/retort-local-.../ : soccer_mcp/{__init__,__main__,data_store,
normalize,queries,server}.py + all 8 tests/*.py
server.py 85 lines executed · queries.py 534 · test_server.py 166
=> MCP server imported and round-trip tests ran successfully.
```

Skip detection (step 5): `grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/` → **0 matches**. Effective tests = 110.

## Architecture (inline — run-summary skill not invokable here)

Clean four-layer package `soccer_mcp/`:
- `normalize.py` (256 LOC) — team-name canonicalisation (accent/state-suffix/alias), multi-format date parsing, position families.
- `data_store.py` (329 LOC) — loads/merges 6 CSVs into unified `Match` records + FIFA players; `primary` flags mark authoritative records to avoid double-counting overlapping sources.
- `queries.py` (732 LOC) — the query engine (match/team/player/competition/statistics) returning JSON-serialisable dicts.
- `server.py` (203 LOC) — thin MCP tool wrappers over `queries`; stdio entrypoint via `__main__.py`.

Dependency direction `server → queries → data_store → normalize` (no cycles).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, `soccer_mcp/`) | 1537 |
| Lines of code (tests) | 1036 |
| Files (source, excl. data/artifacts) | 22 |
| Dependencies (requirements.txt) | 3 (mcp, pytest, pytest-cov) |
| Tests total | 110 |
| Tests effective | 110 |
| Skip ratio | 0% |
| test_coverage (stored) | 0.98 |

## Findings

Top findings (full list in `findings.jsonl`) — all informational; no defects:

1. [info] requirements.txt pins `mcp>=2.0`, resolvable only in the scorer env (globally installed mcp is 1.28.1).
2. [info] 17 MCP tools exposed, beyond the spec's minimum query set (enhancement).
3. [info] Cross-source de-duplication with primary-record flags prevents double-counting (enhancement).
4. [info] Top-scorer is team-level, not individual — documented data limitation (spec marks this optional).

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/brazil-llamacpp/runs/agent=hermes-local_language=python_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/quality scores
grep -rE "pytest\.skip|@pytest\.mark\.skip|xfail" tests/   # skip detection (0)
grep -rc "def test_" tests/*.py                   # 110 test functions
ls data/kaggle/                                   # 6 CSV datasets present
# tests NOT re-run per skill; evidence from scores.json + .coverage DB
```
