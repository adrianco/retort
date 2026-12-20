# Evaluation: brazil · go · llamacpp/Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `../../REQUIREMENTS.json`, R1–R12)
- **Tests:** 15 test functions, all passing (`defect_rate=1.0`); 0 effectively skipped this run (1 conditional skip guard did not fire)
- **Build:** pass — from `defect_rate=1.0` / `test_coverage=0.689` in `scores.json` (not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; agent reports `go vet` clean
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores are read from `scores.json` (inline gate output), per the evaluate-run skill — build/test/lint were **not** re-run. `scores.json`: `code_quality=1.0`, `test_coverage=0.689`, `defect_rate=1.0`, `maintainability=0.4945`, `idiomatic=0.6`, `token_efficiency=0.0133`. `defect_rate=1.0` ⇒ build + tests succeeded; `test_coverage=0.689` is a coverage ratio (tests executed), not a pass-rate failure.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `mcp.go` JSON-RPC 2.0: `Handle`/`dispatch`/`Serve`; `initialize`, `tools/list`, `tools/call`, `resources/*`, `prompts/*`, `ping`; tested `mcp_test.go:22,33,60` |
| R2 | Loads provided data/kaggle datasets | ✓ implemented | `store.go:285 Load()` reads all six CSVs; `data/kaggle/` present (all 6 files); `mcp_test.go:72 TestRealDataLoads` asserts ≥17k matches / ≥18k players |
| R3 | Match query by team (home/away/either) | ✓ implemented | `query.go:22 SearchMatches` Team/HomeTeam/AwayTeam filters; tested `store_test.go:195` |
| R4 | Filter by date range and/or season | ✓ implemented | `query.go` From/To (`ParseDate`) + Season filter; tested `store_test.go:197` (date range) |
| R5 | Filter by competition | ✓ implemented | `normalize.go:249 CompetitionMatches` + `CompetitionGroup`; spans Brasileirão/Copa do Brasil/Libertadores; tested `store_test.go:201,205` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `query.go:113 TeamStats`; tested `store_test.go:127 TestTeamStatsHomeOnly` |
| R7 | Player search by name | ✓ implemented | `query.go:406 SearchPlayers` Name (normalized substring); tested `store_test.go:179` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `query.go:406` Nationality/Club/Position/MinOverall; returns Overall/Potential; tested `store_test.go:169` |
| R9 | Season standings computed from matches | ✓ implemented | `query.go:158 Standings` (3/1/0 points, GD tiebreak); tested `store_test.go:141` + real-data `mcp_test.go:90` (Flamengo 2019 = 90 pts) |
| R10 | Aggregate statistics | ✓ implemented | `query.go` CompetitionStats (avg goals, home/away/draw rates), BiggestWins, TopScoringTeams, BestRecord; tested `store_test.go:157` |
| R11 | Head-to-head between two teams | ✓ implemented | `query.go:85 HeadToHead` W/L/D; tested `store_test.go:115` + `mcp_test.go:40` |
| R12 | Automated tests of query capabilities | ✓ implemented | `store_test.go` (11 funcs), `mcp_test.go` (4 funcs); `test_coverage=0.689 > 0`, `defect_rate=1.0` |

No requirement is missing or partial.

## Build & Test

Not re-run — stored scores used per the evaluate-run skill (`scores.json`).

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0133, "test_coverage": 0.689,
              "defect_rate": 1.0, "maintainability": 0.4945, "idiomatic": 0.6}
# defect_rate=1.0 ⇒ `go build` + `go test ./...` succeeded.
# Agent stdout: "go vet clean, go test ./... passing"; real data live-verified (Flamengo 90 pts, 2019).
```

Test inventory (static): 15 `func Test*` across `store_test.go` (11) and `mcp_test.go` (4).
One conditional `t.Skipf` guard (`mcp_test.go:75`) that fires only when `data/kaggle` is
missing — it did not fire here (data present), so effective tests = 15.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, 7 .go) | 1,977 |
| Lines of code (tests, 2 .go) | 327 |
| Files (non-artifact) | 29 (incl. data/kaggle CSVs, docs) |
| Go source modules | 7 |
| Dependencies | 0 (stdlib only — no go.sum) |
| Tests total | 15 |
| Tests effective | 15 |
| Skip ratio | 0% (1 non-firing conditional guard) |
| API calls (agent) | 48 |
| Total tokens (agent) | 3,140,676 |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] TestRealDataLoads self-skips if `data/kaggle` is absent — conditional guard, did not fire this run (`mcp_test.go:75`).
2. [info] Stale literals in two test failure messages — cosmetic, tests pass (`store_test.go:95,149`).
3. [info] Aggregate stats exceed the spec's R10 minimum — work beyond spec, not a deduction.

No critical, high, or medium findings.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/brazil/runs/agent=hermes-local_language=go_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../REQUIREMENTS.json                        # pinned R1–R12 checklist
grep -nE "^func Test" *_test.go                    # 15 test functions
grep -rnE "t\.Skip\(|t\.Skipf\(" . --include="*.go"  # 1 conditional skip guard
# Optional full re-run (slow; skill says prefer stored scores):
#   go test ./...
```
