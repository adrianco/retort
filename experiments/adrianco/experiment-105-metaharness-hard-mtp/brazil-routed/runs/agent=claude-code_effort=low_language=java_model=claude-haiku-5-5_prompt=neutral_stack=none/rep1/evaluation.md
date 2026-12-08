# Evaluation: agent=claude-code effort=low language=java model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=java, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `brazil-routed/REQUIREMENTS.json`)
- **Tests:** 45 defined / 45 effective (0 skipped at runtime; 1 `assumeTrue` guard, data present so it ran)
- **Build:** pass — from `scores.json` (`test_coverage=1.0`, `defect_rate=1.0`)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 0 info)

Mechanical scores (from `scores.json`, not re-run): `test_coverage=1.0`,
`code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.540`, `idiomatic=0.85`,
`token_efficiency=0.0080`.

## Requirements

Pinned checklist (R1–R12) from `brazil-routed/REQUIREMENTS.json`; prompt factor
`neutral` adds no checkable instructions (P list empty).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `McpServer.java` JSON-RPC 2.0 stdio; `tools/list`+`tools/call`; 9 tools in `Tools.definitions()` |
| R2 | Loads/uses `data/kaggle/` datasets | ✓ implemented | `SoccerData.load()` reads all 6 CSVs via `Csv.readWithHeader`; `RealDatasetTest` loads them |
| R3 | Match query by team (home/away/either) | ✓ implemented | `SoccerQueries.findMatches` + `MatchFilter.venue`/`sideOf`; tool `search_matches` |
| R4 | Match query by date range / season | ✓ implemented | `MatchFilter.from/to/season`; `matchPredicate` lines 99–102 |
| R5 | Match query by competition | ✓ implemented | `competitionMatches` (Brasileirão/Copa do Brasil/Libertadores); datasets tagged per source |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `SoccerQueries.teamRecord` → `Record`; tool `team_record` |
| R7 | Player search by name | ✓ implemented | `findPlayers` name-token match; tool `search_players`; `RealDatasetTest` finds "Neymar Jr" |
| R8 | Players by nationality/club + ratings | ✓ implemented | `PlayerFilter.nationality/club`, `Player.overall`; `search_players`/`club_player_summary` |
| R9 | Season standings from match results | ✓ implemented | `SoccerQueries.standings` computes pts/GD; `RealDatasetTest` asserts Flamengo 90pts 2019 |
| R10 | Aggregate stats (avg goals, home/away, biggest wins) | ✓ implemented | `SoccerQueries.statistics` + `rankTeams`; tool `match_statistics` |
| R11 | Head-to-head between two teams | ✓ implemented | `SoccerQueries.headToHead` → W/L/D + goals; tool `head_to_head` |
| R12 | Automated tests covering queries | ✓ implemented | 45 JUnit 5 tests across 5 suites; `test_coverage=1.0` (build + all tests pass) |

**Enhancements beyond spec (not deductions):** overlap de-duplication across match
files (`MatchIndex`), team-state unification, multi-format date & FIFA money parsing,
`rank_teams` and `dataset_info` tools, relegation-zone annotation in standings.

## Build & Test

Build/test not re-run — stored mechanical scores used per skill policy.

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.540, "idiomatic": 0.85, "token_efficiency": 0.0080}
# test_coverage=1.0 ⇒ `mvn test` built and all 45 tests passed.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src, Java, incl. tests) | 2651 |
| Main source LOC | 2070 |
| Test LOC | 581 |
| Files (excl. build/data/logs) | 28 |
| Dependencies (pom.xml) | 1 (junit-jupiter, test scope) |
| Tests total | 45 |
| Tests effective | 45 |
| Skip ratio | 0% (1 data-presence `assumeTrue` guard; data present) |

## Findings

Full list in `findings.jsonl`:

1. [low] RealDatasetTest conditionally skipped when real data absent (defensive guard; data present so it ran) — `RealDatasetTest.java:24`

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=java_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                              # stored mechanical scores (build+test)
grep -rE "@Test|@ParameterizedTest" src/test | grep -c "@"   # 45
grep -rnE "@Disabled|@Ignore|assumeTrue" src/test            # 1 assumeTrue guard
# Optional full re-run: mvn -q test
```
