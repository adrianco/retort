# Evaluation: swift · claude-haiku-5-5 · effort=low · prompt=neutral · stack=none · rep 1

## Summary

- **Factors:** language=swift, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 51 functions, all effective (test_coverage=1.0 ⇒ build + all tests passed); 1 guarded skip (did not fire — dataset present)
- **Build:** pass — from `test_coverage=1.0` / `defect_rate=1.0` in `scores.json` (not re-run)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `scores.json` (inline gate output); build/test/lint were **not** re-run per the skill's "read stored scores" rule.

## Requirements

Pinned checklist from `brazil-routed/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tool handlers | ✓ implemented | `Sources/SoccerCore/MCPServer.swift` (JSON-RPC 2.0: initialize/ping/tools/list/tools/call); `Sources/BrazilianSoccerMCP/main.swift` stdio loop |
| R2 | Load datasets in data/kaggle | ✓ implemented | `DataLoader.swift:39 load(from:)` reads 6 CSVs; `data/kaggle/` present (11M, 6 files) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `ToolCatalog.swift` search_matches `team`+`venue(home/away/any)`; `MatchQueries.swift:93 findMatches` |
| R4 | Filter by date range / season | ✓ implemented | search_matches `season`/`from`/`to`; `MatchFilter` in `Models.swift` |
| R5 | Filter by competition | ✓ implemented | search_matches `competition`; loader maps Brasileirão/Copa do Brasil/Libertadores (`DataLoader.swift`) |
| R6 | Team W/L/D record + goals | ✓ implemented | team_record tool; `MatchQueries.swift:113 teamRecords`; `Format.record` |
| R7 | Search players by name | ✓ implemented | search_players `name`; `PlayerQueries.swift:49 findPlayers` |
| R8 | Players by nationality/club + ratings | ✓ implemented | search_players `nationality`/`club`/`min_overall`; `Format.player` emits overall/potential |
| R9 | Standings computed from results | ✓ implemented | standings tool; `MatchQueries.swift:152 standings` (3/1/0 pts, computed) |
| R10 | Aggregate stats | ✓ implemented | league_statistics; `MatchQueries.swift:174 leagueStatistics` (avg goals, home/away rates, biggest wins) |
| R11 | Head-to-head between two teams | ✓ implemented | head_to_head tool; `MatchQueries.swift:156 headToHead` |
| R12 | Automated tests of queries | ✓ implemented | 51 tests across 5 files; `test_coverage=1.0` |

Enhancements beyond spec (not deductions): `team_rankings` and `brazilian_players_by_club` tools; thorough team-name normalization (`TeamIdentity.swift`, `TextFold.swift`).

## Build & Test

Not re-run. Stored mechanical scores (`scores.json`):

```text
test_coverage = 1.0    # swift build + swift test succeeded, all tests passed
defect_rate   = 1.0    # build+test success
code_quality  = 0.8333
maintainability = 0.7756
idiomatic     = 0.8
token_efficiency = 0.0136
```

51 test functions discovered; one conditional `XCTSkip` (`DataLoaderTests.swift:67`) guards a real-dataset test when `data/kaggle` is absent — the dataset is present in this archive, so it executed.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Swift, source+tests) | 1884 |
| Files (excl. .git/.build/data) | 30 |
| Modules (Sources) | 13 |
| Test files | 5 |
| Tests total | 51 |
| Tests effective | 51 |
| Skip ratio | 0% (1 guarded skip did not fire) |
| MCP tools exposed | 8 |

## Findings

Top items (full list in `findings.jsonl` — all info-level):

1. [info] Real-dataset load test is conditionally skipped when data/kaggle is absent (did not fire here)
2. [info] Two tools beyond the required capabilities (team_rankings, brazilian_players_by_club)
3. [info] Thorough team-name normalization for a low-effort run

No critical/high/medium/low findings. This run fully implements the spec and passes build + all tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=swift_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../../REQUIREMENTS.json                    # pinned 12-item checklist
find Sources Tests -name '*.swift' | xargs wc -l  # LOC
grep -rnE 'func test' Tests/ | wc -l              # 51 test functions
# optional, slow — re-verify build+test (NOT required; scores already stored):
# swift test
```
