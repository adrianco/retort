# Evaluation: Qwen4-35B-A3B-mtp · brazilian-soccer-mcp · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp, effort=default
- **Status:** ok — clean pass (succeeded=true in `_meta.json`)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 123 test functions, 0 skipped (123 effective); stored `test_coverage=0.93`, `defect_rate=1.0` ⇒ build + tests passed
- **Build:** pass — from stored scores (`defect_rate=1.0`); not re-run per skill (run env was Python 3.13 / mcp 2.3.0; this machine has mcp 1.28.1 which cannot import)
- **Lint / quality:** `code_quality=0.8333`, `idiomatic=0.72`, `maintainability=0.4819` (stored)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

## Requirements

Pinned checklist from `../../../../REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `server.py:68 create_server` → `MCPServer`, 21 tools/3 resources/1 prompt; server.py 215 lines covered; `tests/test_server.py` drives in-process `mcp.Client` |
| R2 | Loads provided `data/kaggle/` datasets | ✓ implemented | `loaders.py` (376 lines covered) reads the 6 CSVs present in `data/kaggle/`; `tests/test_loaders.py` asserts dedup counts |
| R3 | Match query by team (home/away/either) | ✓ implemented | `server.py:112 search_matches(team/home/away/opponent)` → `store.search_matches`; tested in test_store/test_server |
| R4 | Filter by date range / season | ✓ implemented | `search_matches(season, date_from, date_to)`; `date_from`/`date_to` exercised in `tests/test_server.py` |
| R5 | Filter by competition | ✓ implemented | `search_matches(competition)` + `list_competitions` spanning Brasileirão/Copa do Brasil/Libertadores |
| R6 | Team record W/L/D + goals for/against | ✓ implemented | `store.team_record` (store.py:430); tested (×2 in test_store) |
| R7 | Player search by name | ✓ implemented | `server.py:243 search_players(name)` / `get_player`; tested |
| R8 | Players by nationality/club + ratings | ✓ implemented | `search_players(nationality, club, min_overall, max_overall)` + `top_players` / `players_at_brazilian_clubs` |
| R9 | Season standings computed from matches | ✓ implemented | `store.league_table` (store.py:626, 3 pts/win); test_store asserts tables vs historical record 2019–2022 (×9) |
| R10 | Aggregate statistics | ✓ implemented | `goal_statistics`, `biggest_wins`, `best_records`; tested |
| R11 | Head-to-head between two teams | ✓ implemented | `store.head_to_head` (store.py:331); tested (×4) |
| R12 | Automated tests over query capabilities | ✓ implemented | 123 tests, 0 skips, `test_coverage=0.93 (>0)`; all store methods + all tools invoked across the suite |

Prompt factor = `neutral` (methodology-neutral; only asks to "include tests that
demonstrate the implementation meets the requirements" — satisfied by R12). No
additional `P*` requirements.

## Build & Test

Not re-run (skill §2): stored scores stand in. `defect_rate=1.0` ⇒ build + tests
succeeded; `test_coverage=0.93` is the coverage fraction (agent log: "pytest
140/140" — 123 `def test_` functions, remainder parametrized). Coverage map shows
`store.py` 927, `loaders.py` 376, `normalize.py` 259, `server.py` 215, `models.py`
111 lines executed — every runtime module exercised (`demo.py`/`__main__.py` not
imported by tests, as expected).

> Note: this machine's system python (3.11, mcp 1.28.1) cannot import `mcp` at all
> (pydantic `TypeAdapter` mismatch), so re-running here is impossible — another
> reason to rely on the stored scores per the skill.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (py, src+tests) | 3996 |
| Source files (py) | 13 |
| Dependencies (runtime) | 1 (`mcp>=2.0`) |
| Tests total (def test_) | 123 |
| Tests effective (passed+failed, 0 skips) | 123 |
| Skip ratio | 0% |
| test_coverage (stored) | 0.93 |
| code_quality / idiomatic / maintainability | 0.83 / 0.72 / 0.48 |
| Wall-clock (mtime span) | ~72 min (03:43 → 04:55) |

## Findings

Full list in `findings.jsonl` — all low/info (no correctness defects found):

1. [low] `dep-1` — server pins `mcp>=2.0` and imports `MCPServer`, which is absent from mcp 1.x; a portability/reproducibility note (it imported & ran in the pinned run env).
2. [low] `maint-1` — `store.py` is a single 1282-line module (maintainability=0.48).
3. [info] `enh-1` — exceeds spec: 21 tools / 3 resources / 1 prompt vs 12 required capabilities, all tested.

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=hermes-local_effort=default_language=python_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                 # stored mechanical scores (do NOT re-run toolchain)
cat ../../../../REQUIREMENTS.json   # pinned R1–R12 checklist
python3 -c "import coverage;c=coverage.Coverage(data_file='.coverage');c.load();print(sorted(f.split('brazilian_soccer_mcp/')[-1] for f in c.get_data().measured_files()))"
grep -rnE 'pytest\.skip|@pytest\.mark\.skip|xfail' tests/   # -> 0 skips
```
