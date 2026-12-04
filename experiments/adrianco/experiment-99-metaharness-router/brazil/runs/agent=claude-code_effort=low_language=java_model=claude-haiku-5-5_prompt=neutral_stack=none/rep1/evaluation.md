# Evaluation: agent=claude-code effort=low language=java model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=java, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `brazil/REQUIREMENTS.json`)
- **Tests:** 42 total, 42 effective (0 skipped) — all pass (`test_coverage=1.0`)
- **Build:** pass (`test_coverage=1.0 ⇒ build + tests ran` from `scores.json`)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `scores.json` (inline gate, run not yet in retort.db):
`code_quality=1.0, test_coverage=1.0, defect_rate=1.0, maintainability=0.777, idiomatic=0.85, token_efficiency=0.0127`.
Per the skill, build/test/lint were **not** re-run — the stored mechanical scores stand in.

The prompt factor is `neutral` (`prompts/neutral.md`), which prescribes no methodology and only asks for tests — fully covered by R12. No additional `P*` requirements.

## Requirements

Pinned checklist from `brazil/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `McpServer.java:576` JSON-RPC 2.0 `initialize`/`tools/list`/`tools/call`; `McpTools.descriptors()` registers 9 tools |
| R2 | Load & use data/kaggle datasets | ✓ implemented | `DataLoader.java:688` reads 6 CSVs from `data/kaggle`; `QueriesTest.java:212` loads the real dir; all 6 CSVs present on disk |
| R3 | Match query by team (home/away/either) | ✓ implemented | `Queries.findMatches` + `involves()` (`Queries.java:224`) match home OR away; `teamRecord` adds `Venue.HOME/AWAY/ANY` |
| R4 | Filter by date range and/or season | ✓ implemented | `Queries.java:48-50` season + `from`/`to` filters; `QueriesTest.dateRange` (`:82`) |
| R5 | Filter by competition (Brasileirão, Copa do Brasil, Libertadores) | ✓ implemented | `competitionMatches()` (`Queries.java:228`); DataLoader loads all three competition files (`:693-697`) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `Queries.teamRecord` (`:56`) → `TeamRecord`; `QueriesTest.homeRecord`/`allVenues` |
| R7 | Player search by name | ✓ implemented | `Queries.searchPlayers` name filter (`:167`); `QueriesTest.searchByName` (`:179`) |
| R8 | Players by nationality/club with ratings | ✓ implemented | `searchPlayers` nationality/club filters return `overall`/`potential` (`:168-169`); `brazilianAtClub` test (`:187`) |
| R9 | Season standings computed from matches | ✓ implemented | `Queries.standings` (`:106`) aggregates match results; `flamengo2019` test (`:217`) verifies 90 pts vs real data |
| R10 | Aggregate stats (avg goals, home vs away, biggest wins) | ✓ implemented | `goalStats` (`:141`) + `biggestWins` (`:131`); `goalStats`/`biggestWins` tests (`:156`,`:167`) |
| R11 | Head-to-head between two teams | ✓ implemented | `Queries.headToHead` (`:86`); `headToHead`/`flaFlu` tests (`:121`,`:238`) |
| R12 | Automated tests covering query capabilities | ✓ implemented | 42 `@Test` across 6 classes; `test_coverage=1.0` (all pass); no skips |

## Build & Test

Not re-run (per skill §2). Signal taken from `scores.json`:

```text
test_coverage = 1.0   # ⇒ mvn test built and ran; all tests passed
defect_rate   = 1.0   # ⇒ build + test succeeded
code_quality  = 1.0   # lint/quality
```

Test inventory (grepped, not executed):

```text
QueriesTest     17 @Test   (match/team/standings/stats/player + RealData vs data/kaggle)
McpServerTest   10 @Test   (initialize, tools/list, tools/call, notifications, errors, stdio session)
DataLoaderTest   5 @Test
JsonTest         4 @Test
CsvTest          3 @Test
TeamNamesTest    3 @Test
Total           42 @Test, 0 skipped/disabled
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (main, source only) | 1422 |
| Lines of code (test) | 619 |
| Files (excl. target/.git/data) | 29 |
| Runtime dependencies | 0 (JDK only; JUnit is test-scope) |
| Tests total | 42 |
| Tests effective | 42 |
| Skip ratio | 0% |

## Findings

No critical/high/medium/low findings. 3 info-level observations (full list in `findings.jsonl`):

1. [info] Tests assert against known real-world results (Flamengo 2019 = 90 pts), not just a fixture.
2. [info] Match de-duplication across the five overlapping match CSVs, with a test guarding it.
3. [info] Hand-written JSON/CSV parsers; zero runtime dependencies.

## Reproduce

```bash
cd "/Users/adriancockcroft/code/retort/experiments/adrianco/experiment-99-metaharness-router/brazil/runs/agent=claude-code_effort=low_language=java_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                    # stored mechanical scores (build/test/lint)
cat ../../../REQUIREMENTS.json                     # pinned requirement checklist
grep -rh "@Test" src/test/java/brazilsoccer/*.java | wc -l   # 42
grep -rnE "@Disabled|@Ignore|assumeTrue" src/test/java       # 0 skips
# Optional full re-run (NOT required; skill reads stored scores):
# mvn -q test
```
