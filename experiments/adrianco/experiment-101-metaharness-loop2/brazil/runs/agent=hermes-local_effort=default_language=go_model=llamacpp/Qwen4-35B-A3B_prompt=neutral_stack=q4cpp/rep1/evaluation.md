# Evaluation: Qwen4-35B-A3B · go · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, fixed denominator 12)
- **Tests:** all passed / 0 failed / 0 effective skips (38 `TestXxx` funcs across 5 files, many with sub-tests) — 2 `testing.Short()` guards do not skip in the default run
- **Build:** pass (defect_rate=1.0 from scores.json)
- **Lint:** pass — code_quality=1.0 from scores.json
- **Architecture:** `run-summary` skill unavailable in this environment — summary not generated
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

Mechanical scores (from `scores.json`, not re-run): test_coverage=0.80, code_quality=1.0,
defect_rate=1.0, maintainability=0.455, idiomatic=0.78, token_efficiency=0.0054.
`defect_rate=1.0` ⇒ build + tests succeeded; `test_coverage=0.80` is the coverage fraction.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `internal/mcp/protocol.go:16` (JSON-RPC 2.0, proto 2024-11-05), `server.go:106` dispatch (initialize/tools.list/tools.call), `tools.go:128` 10 tools registered |
| R2 | Loads provided data/kaggle CSVs | ✓ implemented | `internal/store/store.go:97` loads 5 match CSVs + `fifa_data.csv:213`; `data_test.go:11` verifies exact row counts (4180/1337/1255/10296/6886, 18207 players) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `internal/store/query.go:28` SearchMatches Team/HomeTeam/AwayTeam filters; `data_test.go:344` TestSearchMatchesFilters |
| R4 | Filter by date range and/or season | ✓ implemented | `query.go:74` season filter, `:77-82` DateFrom/DateTo; `tools.go:296` date parsing; tested `data_test.go:372` |
| R5 | Filter by competition (Brasileirão/Cup/Libertadores) | ✓ implemented | `store.go:484` competitionAliases + `NormalizeCompetition:514`; spans all datasets |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `query.go:143` TeamRecord (home/away split); `data_test.go:411` TestTeamRecord, `:204` cross-file merge (12-4-3, 24-11 verified) |
| R7 | Player search by name | ✓ implemented | `tools.go:447` toolSearchPlayers Name; `data_test.go:454` Neymar (overall 92, LW) |
| R8 | Filter players by nationality/club + ratings | ✓ implemented | `tools.go:456` Nationality/Club/Position/MinOverall; `data_test.go:469` Brazil=827, Atlético-MG=20 |
| R9 | Season standings computed from matches | ✓ implemented | `query.go:433` computeTable (3pt/win, Brazilian tie-breakers); `data_test.go:90` 2019 Flamengo 90pts verified vs raw CSV |
| R10 | Aggregate statistical analysis | ✓ implemented | `query.go:738` LeagueSummary (avg goals, home win rate, best home/away, biggest wins); `data_test.go:586` 876 goals / 2.3 avg verified |
| R11 | Head-to-head between two teams | ✓ implemented | `query.go:250` HeadToHead (W/D/L, goals, last meeting); `data_test.go:309` TestHeadToHead |
| R12 | Automated tests covering queries | ✓ implemented | 38 test funcs; `spec_questions_test.go:29` drives 25 spec sample questions + BDD scenarios; test_coverage=0.80 > 0 |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology (no checkable `P*` instructions).

## Build & Test

Not re-run — stored scores used per the skill (build+test on a compiled language is the slowest step).

```text
scores.json: {"defect_rate": 1.0, "test_coverage": 0.80, "code_quality": 1.0}
# defect_rate=1.0 ⇒ `go build ./...` + `go test ./...` succeeded
# test_coverage=0.80 ⇒ 80% statement coverage
```

Test inventory (grepped, not executed):
```text
main_test.go                      2 funcs (binary end-to-end over stdio, -version) — 2 short-mode guards
internal/mcp/spec_questions_test.go  2 funcs (25 spec Q&A sub-tests + gherkin BDD)
internal/mcp/server_test.go       13 funcs
internal/store/data_test.go       16 funcs (row counts, dedup, standings, finals — data-verified)
internal/store/normalize_test.go   5 funcs
```

## Metrics

| Metric | Value |
|--------|-------|
| Source files (.go) | ~17 (37 files incl. data CSVs + logs) |
| Dependencies | 0 (Go stdlib only — empty go.sum) |
| Test functions | 38 |
| Effective tests (default run) | 38 (0 skipped) |
| Conditional skips (`-short` only) | 2 |
| Build | pass |
| code_quality | 1.0 |
| test_coverage | 0.80 |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] TestBinaryEndToEnd skips under `-short` (main_test.go:17) — runs in the default scoring run
2. [low] TestBinaryVersionFlag skips under `-short` (main_test.go:82)
3. [info] Knowledge-graph / derbies / cross-file overview tools beyond spec (tools.go:128)
4. [info] Cross-file dedup with score-merge + away-goals cup resolution (store.go:270)

No critical, high, or medium findings. The run fully implements the spec, tests execute and
pass, and uses only the provided datasets.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/brazil/runs/agent=hermes-local_effort=default_language=go_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
grep -rEn "t\.Skip\(" . --include="*.go"          # skip guards
grep -rEc "^func Test" --include="*.go" .          # test function count
# (optional) go test ./...                         # re-run; defect_rate=1.0 confirms pass
```
