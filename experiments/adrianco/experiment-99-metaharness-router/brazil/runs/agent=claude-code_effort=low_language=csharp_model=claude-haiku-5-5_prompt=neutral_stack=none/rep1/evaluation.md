# Evaluation: agent=claude-code effort=low language=csharp model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=csharp, model=claude-haiku-5-5, agent=claude-code, prompt=neutral, effort=low, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 42 passed / 0 failed / 0 skipped (42 effective) — from `scores.json` `test_coverage=1.0`
- **Build:** pass — not re-run (`test_coverage=1.0` in `scores.json` ⇒ build + all tests passed)
- **Lint:** pass — not re-run (`code_quality=1.0` in `scores.json`)
- **Architecture:** `run-summary` skill unavailable in this environment — summary not generated
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `scores.json` (inline gate output): `test_coverage=1.0`, `code_quality=1.0`,
`defect_rate=1.0`, `maintainability=0.759`, `idiomatic=0.85`. Build/test/lint were **not**
re-run per the evaluate-run skill (stored mechanical scores stand in).

## Requirements

Checklist is the pinned `brazil/REQUIREMENTS.json` (12 items, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `Mcp/JsonRpcServer.cs` (initialize/ping/tools/list/tools/call, protocol 2024-11-05); `Mcp/SoccerTools.cs:21-73` registers 7 tools; `Program.cs:27-32` stdio loop |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `Data/DatasetLoader.cs:28-53` reads all 6 CSVs via `Data/CsvReader.cs`; `DatasetLoaderTests.cs` loads the real folder |
| R3 | Match query by team (home/away/either) | ✓ implemented | `Data/SoccerDatabase.cs:53-85` `SearchMatches` with `Venue` filter; `SoccerDatabaseTests.cs:17-31` |
| R4 | Filter by date range and/or season | ✓ implemented | `SoccerDatabase.cs:81-83` (`season`, `from`, `to`); `SoccerDatabaseTests.cs:33-37` |
| R5 | Filter by competition (Brasileirão/Copa do Brasil/Libertadores) | ✓ implemented | `SoccerDatabase.cs:226-242` `CompetitionMatches` (incl. short forms); `DatasetLoaderTests.cs:23-31` asserts all competitions present |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `SoccerDatabase.cs:88-103` `GetTeamRecord`; `SoccerDatabaseTests.cs:46-62` |
| R7 | Player search by name | ✓ implemented | `SoccerDatabase.cs:202-206`; `SoccerDatabaseTests.cs:97-101` (accent-folded) |
| R8 | Filter players by nationality/club with ratings | ✓ implemented | `SoccerDatabase.cs:207-222`; `SoccerDatabaseTests.cs:91-95,103-107` |
| R9 | Season standings calculated from results | ✓ implemented | `SoccerDatabase.cs:127-143` points = 3W+1D, computed from matches; `SoccerDatabaseTests.cs:71-81` |
| R10 | Aggregate statistics | ✓ implemented | `SoccerDatabase.cs:165-190` `GetStatistics` + `BiggestWins`; `SoccerDatabaseTests.cs:109-120` |
| R11 | Head-to-head between two teams | ✓ implemented | `SoccerDatabase.cs:106-121` `HeadToHead`; `SoccerDatabaseTests.cs:64-69`, `McpServerTests.cs:52-60` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 42 tests across 5 files; `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores used per evaluate-run skill step 2.

```text
scores.json
test_coverage = 1.0   # build + all tests passed (test gate)
code_quality  = 1.0   # lint/quality gate
defect_rate   = 1.0   # build+test succeeded
```

Test inventory (static): 35 `[Fact]` + 1 `[Theory]`×7 `[InlineData]` = 42 effective cases,
0 skipped/ignored (no `Skip=`, `[Ignore]`, or trivial `Assert.True(true)`). Covers the CSV
reader, team normalizer, dataset loader (against the real Kaggle files), query engine, and
the JSON-RPC/MCP layer.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (C# source, no obj/bin) | 1505 |
| Source files (.cs, no obj/bin) | 14 |
| Dependencies | xUnit test deps only; runtime uses BCL only (custom `CsvReader`, no NuGet CSV/MCP SDK) |
| Tests total | 42 |
| Tests effective | 42 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl` (2 items):

1. [low] `FixtureKey` omits competition; cross-competition identical fixtures can collapse during dedup (`Models.cs:28`, `DatasetLoader.cs:44-49`)
2. [info] Team-name normalization + cross-source dedup + multi-format date parsing go beyond the spec's data-quality notes (strength)

No requirements missing or partial; no failing, skipped, or disabled tests; no build/lint
failures.

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/brazil/runs/agent=claude-code_effort=low_language=csharp_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../REQUIREMENTS.json                        # pinned 12-item checklist
# static test inventory:
find tests -name '*.cs' -not -path '*/obj/*' -not -path '*/bin/*' \
  -exec grep -cE '\[Fact\]|\[Theory\]|\[InlineData' {} +
# (optional) full verification: dotnet test BrazilianSoccerMcp.sln
```
