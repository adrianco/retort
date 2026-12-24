# Evaluation: agent=hermes-local language=go model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=go, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok — build + tests passed (`defect_rate=1.0`, `test_coverage=0.774` from `scores.json`)
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `brazil/REQUIREMENTS.json`)
- **Tests:** 19 test functions, all pass; 0 failed; 1 conditional skip guard (does not fire — data present); 19 effective
- **Build:** pass (not re-run — `test_coverage=0.774 > 0` and `defect_rate=1.0` from `scores.json`)
- **Lint:** pass — `code_quality=1.0` from `scores.json` (`go vet` clean per agent log)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

The neutral prompt factor (`prompts/neutral.md`) adds no checkable instructions — it only says to use any approach and include tests — so there are no `P*` requirements. TASK.md's pinned 12-item checklist is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `mcp.go:handleRequest` (initialize/tools/list/tools/call over JSON-RPC stdio), `mcp.go:toolDefs` (13 tools) |
| R2 | Loads provided data/kaggle/ datasets | ✓ implemented | `data.go:LoadStore` reads 6 CSVs from `data/kaggle`; all 6 present in run dir |
| R3 | Match query by team (home/away/either) | ✓ implemented | `data.go:SearchMatches` team filter via `teamMatches` against home+away keys |
| R4 | Filter by date range and/or season | ✓ implemented | `data.go:SearchMatches` `From`/`To`/`Season` filters |
| R5 | Filter by competition | ✓ implemented | `SearchMatches` competition filter; `data.go:LoadStore` tags Brasileirao/Copa do Brasil/Copa Libertadores |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `stats.go:TeamStats` returns `TeamRecord` with home/away split |
| R7 | Player search by name | ✓ implemented | `stats.go:SearchPlayers` `Name` substring (accent-folded) |
| R8 | Players by nationality/club with ratings | ✓ implemented | `stats.go:SearchPlayers` `Nationality`/`Club`/`MinOverall`; `Player.Overall/Potential` returned |
| R9 | Season standings computed from matches | ✓ implemented | `stats.go:Standings` computes points/GD/position from results |
| R10 | Aggregate stats (avg goals, home/away, biggest wins) | ✓ implemented | `stats.go:CompetitionStats`, `BiggestWins`, `BestRecords` |
| R11 | Head-to-head between two teams | ✓ implemented | `stats.go:HeadToHead` returns W/L/D + goals + results |
| R12 | Automated tests covering query capabilities | ✓ implemented | 19 tests across `data_test.go`/`mcp_test.go`/`normalize_test.go`; `test_coverage=0.774 > 0` |

Enhancements beyond spec (not deductions): natural-language `ask` tool (`ask.go`), plus `best_records`, `list_teams`, `list_competitions`, `server_info` tools; cross-source fixture dedup; UF disambiguation for same-named clubs.

## Build & Test

Not re-run — stored scores used per the skill (`scores.json` present from the inline eval gate):

```text
scores.json: {"code_quality": 1.0, "test_coverage": 0.774, "defect_rate": 1.0,
              "maintainability": 0.5551, "idiomatic": 0.6, "token_efficiency": 0.0079}
```

```text
Agent log (_agent_stdout.log):
"Tests: 19 passing (go test -count=1 ./..., go vet clean) — fixture unit tests,
 MCP stdio round-trip, and real-data integration tests"
defect_rate=1.0 ⇒ build + test succeeded; test_coverage=0.774 ⇒ tests executed (coverage 77.4%).
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source .go, excl tests) | 1650 |
| Lines of code (tests) | 403 |
| Files (excl .git) | 29 |
| Dependencies (third-party) | 0 (stdlib only; `go.mod` lists none) |
| Tests total | 19 |
| Tests effective | 19 |
| Skip ratio | 0% (1 conditional guard, does not fire) |
| test_coverage (stored) | 0.774 |
| code_quality (stored) | 1.0 |

## Findings

Full list in `findings.jsonl`:

1. [low] Real-data tests skip (not fail) when `data/kaggle` is unloadable — `data_test.go:143`. Guard does not fire here (data present).
2. [info] Natural-language `ask` tool and extra query tools beyond the spec — `ask.go`, `mcp.go:toolDefs`.

## Reproduce

```bash
cd "experiments/adrianco/experiment-120-muse-brazil-reps/brazil/runs/agent=hermes-local_language=go_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
grep -rhE "^func (Test|Benchmark)" *_test.go | wc -l   # 19 test functions
grep -rnE "t\.Skip" . --include="*.go"            # 1 conditional skip guard
# Optional full rebuild (NOT required — scores are authoritative):
# go test -count=1 ./... && go vet ./...
```
