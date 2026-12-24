# Evaluation: Muse-Glimmer-1.5-30B python q4cpp (neutral) · rep 1

## Summary

- **Factors:** language=python, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 48 passed / 0 failed / 0 skipped (48 effective)
- **Build:** pass — from `defect_rate=1.0` (retort scores.json); `pip install .` succeeds (agent log)
- **Lint:** pass — `code_quality=0.8333` (retort scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

Scores read from `scores.json` (inline gate output — not re-run):
`test_coverage=0.88`, `defect_rate=1.0`, `code_quality=0.8333`, `maintainability=0.6257`,
`idiomatic=0.7`, `token_efficiency=0.0062`. `defect_rate=1.0` ⇒ build + tests passed;
`test_coverage=0.88` is the line-coverage fraction (tests executed), not a gate failure.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `soccer/mcp_server.py` initialize/tools/list/tools/call, 15 tools; `tests/test_soccer.py:205` mcp_initialize_and_tools_list |
| R2 | Loads provided data/kaggle CSVs | ✓ implemented | `soccer/loaders.py:117` LOADERS (6 files); `test_dataset_summary_covers_all_six_files:122` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `soccer/store.py:47` search_matches(team=…); `test_search_matches_date_range:59` |
| R4 | Match filter by date range / season | ✓ implemented | `store.py:67` season + `date_from/date_to`; `test_search_matches_by_competition_and_season:49` |
| R5 | Match filter by competition | ✓ implemented | `store.py:65` competition_matches across Brasileirão/Copa/Libertadores; `test_search_matches_libertadores_final:54` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `store.py:132` team_statistics; `test_team_statistics_palmeiras_2023:39` |
| R7 | Player search by name | ✓ implemented | `store.py:259` search_players(name); `test_search_players_by_name:139` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `store.py:276` top_players / `285` players_by_club; `test_top_brazilian_players:132`, `test_players_by_club_forward_filter:148` |
| R9 | Season standings calculated from matches | ✓ implemented | `store.py:160` standings (points computed); `test_standings_2019_champion_is_flamengo_90_points:72` |
| R10 | Aggregate statistics | ✓ implemented | `store.py:191` competition_statistics, `185` biggest_wins; `test_competition_statistics_average_goals:94` |
| R11 | Head-to-head between two teams | ✓ implemented | `store.py:114` head_to_head; `test_head_to_head_flamengo_fluminense:26` |
| R12 | Automated tests covering queries | ✓ implemented | `tests/test_soccer.py` 48 cases pass; `test_coverage=0.88` > 0 |

No requirement is missing or partial. The neutral prompt factor adds no checkable
constraints beyond "include tests" (already covered by R12), so there are no `P*` items.

## Build & Test

Not re-run — stored scores used per the skill (compiled/interpreted toolchain already
ran during scoring). Evidence:

```text
retort scores.json: defect_rate=1.0  test_coverage=0.88  code_quality=0.8333
```

```text
agent _agent_stdout.log:
  python -m pytest -q  ->  48 passed (~4s; data load ~0.7s)
  pip install .  succeeds; live stdio MCP handshake + tools/list + ask round-trip works
  2019 Brasileirão standings reproduce the spec exactly: Flamengo 90 pts (28W-6D-4L)
Skip scan: grep pytest.skip/xfail in tests/ -> 0
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1,357 (soccer 1,119 + tests 238) |
| Files (source, excl. data/egg-info/pycache) | 25 (10 .py of interest) |
| Dependencies (runtime) | 0 (stdlib only; `dependencies = []`) |
| Tests total | 48 |
| Tests effective | 48 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; inline gate) |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] Empty-result fallback is dead code in `ask()` — `+` binds before `or`, prefix always truthy (`tools.py:65`, also 110-112, 151)
2. [low] Mixed `and`/`or` precedence in `ask()` competitions branch (`tools.py:146`)
3. [info] Line coverage 0.88, not full — tests pass; some `ask()`/CLI branches unexercised
4. [info] Enhancement: 15 MCP tools + NL `ask()` beyond spec minimum

No critical/high/medium findings. All low/info items are cosmetic or beyond-spec;
none affect spec conformance or test outcomes.

## Reproduce

```bash
cd "experiments/adrianco/experiment-120-muse-brazil-reps/brazil/runs/agent=hermes-local_language=python_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (not re-run)
grep -rE "pytest\.skip|xfail" tests/ | wc -l      # 0 skips
wc -l soccer/*.py tests/*.py                       # LOC
# Optional re-verify (do NOT during a live experiment): python -m pytest -q
```
