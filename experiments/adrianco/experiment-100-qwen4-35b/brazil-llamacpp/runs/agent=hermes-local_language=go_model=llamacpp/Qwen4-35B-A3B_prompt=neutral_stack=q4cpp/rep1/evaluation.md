# Evaluation: Qwen4-35B-A3B · go · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, stack=q4cpp, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 48 passed / 0 failed / 0 skipped (48 effective)
- **Build:** pass — from `scores.json` (`defect_rate=1.0`); not re-run
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `{run_dir}/scores.json` (inline-gate run; no row in `retort.db` yet):
`test_coverage=0.847`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.757`, `idiomatic=0.85`, `token_efficiency=0.0111`.
`test_coverage > 0` and `defect_rate=1.0` ⇒ the build succeeded and the full suite executed and passed; `0.847` is the coverage fraction, not a pass-rate.

The `neutral` prompt factor (`prompts/neutral.md`) prescribes no methodology and adds no checkable instructions, so there are no `P*` requirements — `REQUIREMENTS.json` (12 items) is the complete spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `internal/mcp/server.go` (JSON-RPC 2.0: initialize/ping/tools/list/tools/call), `cmd/brazilian-soccer-mcp/main.go`, `tools.go:73` ToolDefinitions |
| R2 | Loads provided `data/kaggle/` datasets | ✓ implemented | `internal/data/data.go:38` `LoadAll` reads all 6 CSVs; all 6 files present in `data/kaggle/` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `query.go:42` `SearchMatches` → `passesTeams` (query.go:79) |
| R4 | Match query by date range / season | ✓ implemented | `query.go:28` `MatchFilter.{DateFrom,DateTo,Season}`; `passesCommon` (query.go:60) |
| R5 | Match query by competition | ✓ implemented | `passesCommon` → `normalize.CompetitionMatches`; `commonFilters.competition` (tools.go:40) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `stats.go:22` `TeamStats` (wins/draws/losses, goalsFor/Against, winRate) |
| R7 | Player search by name | ✓ implemented | `players.go:61` `SearchPlayers`; `players.go:131` `GetPlayer`; tool `get_player` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `players.go:61` `SearchPlayers` filters nationality/club/position/min_overall, returns `model.Player` ratings |
| R9 | Season standings calculated from matches | ✓ implemented | `stats.go:84` `Standings` computes 3-1-0 table from results; verified by agent (2019 Flamengo 90 pts). Caveat: see finding `std-overlap` |
| R10 | Aggregate statistics | ✓ implemented | `stats.go:178` `LeagueStats` (avg goals/match, home/away win rates), `stats.go:215` `BiggestWins` |
| R11 | Head-to-head between two teams | ✓ implemented | `query.go:115` `HeadToHead` returns W/L/D + goals from team_a's view; tool `head_to_head` |
| R12 | Automated tests covering queries | ✓ implemented | 48 `func Test*` across normalize/data/query/mcp + integration BDD; `test_coverage=0.847` |

## Build & Test

Not re-run — scores read from `scores.json` per the evaluate-run skill (no `retort.db` row for this inline-gate run).

```text
scores.json: defect_rate=1.0  test_coverage=0.847  code_quality=1.0
=> go build + full test suite executed and passed; coverage 84.7%.
```

```text
go test ./... (as scored): 48 test functions, 0 skips
  internal/normalize (9), internal/data (4), internal/query (13),
  internal/mcp (16), integration (6)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Go, source + tests) | 2917 |
| Go source files | 14 |
| Files (excl. .git/dotfiles) | 32 |
| Dependencies | 0 (stdlib only) |
| Tests total | 48 |
| Tests effective | 48 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] `standings`/`league_stats` default double-count the overlapping Brasileirão files (2012–2019) unless the optional `source` arg is passed — mitigated and documented (`README.md:48`).
2. [info] 10 MCP tools exposed, beyond the required query set (`list_teams`, `list_competitions`, `biggest_wins` are extras).

No critical/high/medium findings. All 12 pinned requirements implemented; the suite runs clean with no skipped or disabled tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/brazil-llamacpp/runs/agent=hermes-local_language=go_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -rhE "^func (Test|Benchmark)" --include="*.go" . | wc -l   # 48 test functions
grep -rnE "t\.Skip\(|t\.Skipf\(" --include="*.go" .             # 0 skips
# (optional, re-verify) go test ./...
```
