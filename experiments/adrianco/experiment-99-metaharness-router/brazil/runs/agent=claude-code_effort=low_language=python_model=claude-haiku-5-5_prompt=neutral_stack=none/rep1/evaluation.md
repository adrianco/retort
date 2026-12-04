# Evaluation: agent=claude-code effort=low language=python model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=python, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 76 passed / 0 failed / 0 skipped (76 effective) — coverage 94%
- **Build:** pass (import/collection succeeded) — from `defect_rate=1.0`, `test_coverage=0.94` in `scores.json`
- **Lint:** pass — `code_quality=0.8333` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Prompt factor `neutral` prescribes no methodology and adds no checkable requirements, so the spec is TASK.md / the pinned R1–R12. No `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/soccer_mcp/server.py:214` handle_message (initialize/ping/tools/list/tools/call), `:48` TOOLS, `:250` serve |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `src/soccer_mcp/loaders.py:256` load_all reads 6 CSVs; `src/soccer_mcp/__main__.py:13` DEFAULT_DATA_DIR = data/kaggle |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/soccer_mcp/dataset.py:152` search_matches with venue; `_venue_ok` :385 |
| R4 | Match filter by date range / season | ✓ implemented | `dataset.py:178-183` season + start/end date filters |
| R5 | Match filter by competition | ✓ implemented | `dataset.py:176` competition filter; `normalize.py:29` COMPETITION_ALIASES (Brasileirão/Copa do Brasil/Libertadores) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `dataset.py:218` team_record → TeamRecord (`:32`) with wins/draws/losses/goals |
| R7 | Player search by name | ✓ implemented | `dataset.py:329` search_players(name=...); `_name_matches` :419; tool `search_players` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `dataset.py:349-357` nationality/club/min_overall filters; Player.overall/potential |
| R9 | Season standings computed from matches | ✓ implemented | `dataset.py:263` standings() aggregates points from results, sorts table |
| R10 | Aggregate statistics | ✓ implemented | `dataset.py:290` season_stats (goals/match, home/draw/away %); `:308` biggest_wins |
| R11 | Head-to-head between two teams | ✓ implemented | `dataset.py:241` head_to_head → HeadToHead W/L/D + goals |
| R12 | Automated tests covering query capabilities | ✓ implemented | 76 test fns across 6 files; `test_coverage=0.94` (>0); `tests/test_dataset.py`, `tests/test_server.py`, `tests/test_real_data.py` |

Enhancements beyond spec (not deductions): `ask` NL tool, `finals`, `rank_teams`, `players_by_club` — see `findings.jsonl` E1.

## Build & Test

Scores read from `scores.json` (per the skill: do not re-run the toolchain):

```text
scores.json
  test_coverage   = 0.94   (tests executed; 94% line coverage → build+tests passed)
  defect_rate     = 1.0    (build + test succeeded)
  code_quality    = 0.8333
  maintainability = 0.6834
  idiomatic       = 0.88
  token_efficiency= 0.0097
```

```text
skip scan (grep): pytest.skip / @pytest.mark.skip / xfail
  → 0 skipped tests
test functions (grep '^\s*def test_'): 76
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src) | 1440 |
| Lines of code (tests) | 618 |
| Files (excl. build artifacts) | 32 |
| Dependencies (runtime) | 0 (stdlib only) |
| Tests total | 76 |
| Tests effective | 76 |
| Skip ratio | 0% |
| Test coverage | 94% |

## Findings

Top findings (full list in `findings.jsonl`) — all informational; no defects:

1. [info] E1 — Ships tools beyond the 12-requirement spec (`ask`, `biggest_wins`, `rank_teams`, `season_stats`, `players_by_club`, `finals`)
2. [info] E2 — Zero runtime dependencies; MCP protocol is a hand-rolled JSON-RPC 2.0 over stdio (no MCP SDK)
3. [info] R2-note — `load_all` raises if any of the 6 CSVs is missing (all present in this run)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/brazil/runs/agent=claude-code_effort=low_language=python_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
grep -rEc "pytest\.skip|@pytest\.mark\.skip|xfail" tests/ --include="*.py"   # 0 skips
grep -rE '^\s*def test_' tests/ --include="*.py" | wc -l                     # 76 tests
# full source LOC:
find src tests -name "*.py" -not -path "*/*.egg-info/*" | xargs wc -l | tail -1
```
