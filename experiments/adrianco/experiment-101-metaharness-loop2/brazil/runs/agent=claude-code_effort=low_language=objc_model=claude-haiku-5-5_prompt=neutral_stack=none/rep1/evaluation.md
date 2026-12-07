# Evaluation: agent=claude-code effort=low language=objc model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=objc, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 49 passed / 0 failed / 0 skipped (49 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass — `make` (clang, `-framework Foundation`); not re-run (`test_coverage=1.0`, `defect_rate=1.0`)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

Prompt factor `neutral` adds no checkable instructions ("no particular methodology … include tests"), so there are no `P*` requirements. TASK.md is the whole spec, pinned to the 12-item `REQUIREMENTS.json`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `BSMCPServer.m` JSON-RPC (initialize/ping/tools.list/tools.call); `BSToolRegistry.m:toolDefinitions` 6 tools |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `BSDataStore.m:MatchSources`, `loadMatchesFromDirectory:`, `loadPlayersFromDirectory:` read all 6 CSVs; `main.m:DataDirectory` defaults to data/kaggle |
| R3 | Match query: by team (home/away/either) | ✓ implemented | `BSDataStore.m:MatchInvolvesTeam` + venue; tool `search_matches` |
| R4 | Match query: date range / season | ✓ implemented | `matchesMatchingFilter:` season + dateFrom/dateTo filters |
| R5 | Match query: by competition | ✓ implemented | `CompetitionAliases`, `canonicalCompetitionForQuery:`; spans Serie A/B/C, Copa do Brasil, Libertadores |
| R6 | Team query: W/L/D + goals for/against | ✓ implemented | `recordForTeam:filter:`; tool `team_record` |
| R7 | Player query: search by name | ✓ implemented | `playersMatchingFilter:` name contains; tool `search_players` |
| R8 | Player query: nationality/club + ratings | ✓ implemented | `playersMatchingFilter:` nationality/club/position/min_overall/brazilian_clubs_only |
| R9 | Standings computed from match results | ✓ implemented | `standingsForCompetition:season:` (3-1-0, tiebreakers); tool `competition_standings` |
| R10 | Statistical analysis (avg goals, home/away, biggest wins) | ✓ implemented | `statisticsForFilter:`; tool `league_statistics` |
| R11 | Head-to-head between two teams | ✓ implemented | `BSToolRegistry.m:headToHead:`; tool `head_to_head` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 49 tests in tests/*.m; `test_coverage=1.0` (build + all pass) |

## Build & Test

Mechanical scores read from `scores.json` (not re-run, per skill):

```text
test_coverage   = 1.0   (build + all tests passed)
defect_rate     = 1.0   (build+test succeeded)
code_quality    = 1.0
maintainability = 0.6354
idiomatic       = 0.82
token_efficiency= 0.0089
```

Build: `make` → `clang -fobjc-arc -framework Foundation`, Foundation-only, no third-party deps.
Test: `make test` → `build/run-tests tests/fixtures data/kaggle` runs 49 tests; the full-Kaggle smoke test (`GivenFullKaggleData_WhenLoaded_ThenAllSourcesAreQueryable`) executes because all 6 real CSVs are present in the workspace (fifa_data.csv ~9 MB, etc.).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + tests, .m/.h) | 2330 |
| Files (excl. build/data/.git) | 38 |
| Dependencies | 0 (Foundation only) |
| Tests total | 49 |
| Tests effective | 49 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |
| Agent turns | 60 |
| Agent cost (USD) | 0.599 |
| Agent duration | ~621 s |

## Findings

None. All 12 requirements implemented with passing tests; no skipped/disabled tests, no build/lint failures.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/brazil/runs/agent=claude-code_effort=low_language=objc_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                      # mechanical scores (do not re-run build/test)
cat ../../../REQUIREMENTS.json       # pinned 12-item checklist
grep -rc 'BSRegisterTest(' tests/*.m # test counts per suite
# optional full rebuild+test:
make && make test
```
