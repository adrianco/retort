# Evaluation: agent=hermes-local language=go model=llamacpp/Qwen4-35B-A3B-mtp prompt=neutral stack=q4mtp · rep 2

## Summary

- **Factors:** language=go, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** passed (build + test succeeded) / 0 failed / 0 skipped (3 data-guarded skips present but did not trigger) — scores from `scores.json`
- **Build:** pass — `go build ./...` (per agent log; `defect_rate=1.0` in scores.json)
- **Lint:** pass — `code_quality=1.0` (gofmt/vet clean per agent log)
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 3 low, 2 info)

Scores read from `scores.json` (inline gate output; not re-run):
`test_coverage=0.738`, `defect_rate=1.0`, `code_quality=1.0`, `idiomatic=0.88`,
`maintainability=0.469`, `token_efficiency=0.0068`.

`test_coverage=0.738` (Go statement coverage) with `defect_rate=1.0` means the build
and the full test suite executed and passed against the real CSVs in `data/kaggle/`.
The three `t.Skip` calls are conditional on the dataset directory being absent; the
archive ships the data, so they did not fire (BDD test asserts 77 Fla-Flu matches and
43 Palmeiras-2023 matches — values that require loaded data).

## Requirements

Pinned checklist (`REQUIREMENTS.json`, 12 items) — used verbatim.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `main.go:71` `mcpserver.New`; `internal/mcpserver/tools.go:106` registers 15 tools via `mcp.AddTool` |
| R2 | Loads provided data/kaggle CSVs | ✓ implemented | `internal/store/load.go` loads all 6: Brasileirao, novo_campeonato, Brazilian_Cup, Libertadores, BR-Football, fifa_data; `-check` reports 23,954 matches + 18,207 players |
| R3 | Match query by team (home/away/either) | ✓ implemented | `internal/query/matches.go:106` `SearchMatches`; `tools.go` `search_matches` with Team/HomeTeam/AwayTeam |
| R4 | Match query by date range / season | ✓ implemented | `SearchMatchesParams` DateFrom/DateTo/Season; `query.go:120` `applyFilter` handles season + date bounds |
| R5 | Match query by competition | ✓ implemented | `Competition` filter spanning Brasileirão/Copa do Brasil/Libertadores; `matches.go:44` `ResolveCompetition` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `internal/query/stats.go:86` `TeamStats` → `team_stats` tool (wins/draws/losses, GF/GA, home/away split) |
| R7 | Player search by name | ✓ implemented | `internal/query/players.go:83` `SearchPlayers` (Name), `players.go:317` `PlayerDetails`; `search_players`/`player_details` tools |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `SearchPlayers` Nationality/Club/Position/MinOverall; `players.go:226` `resolveNationality` |
| R9 | Season standings computed from matches | ✓ implemented | `stats.go:499` `Standings` (3 pts/win, computed); `league_standings` tool; test `TestStandings2019Brasileirao` |
| R10 | Aggregate statistics | ✓ implemented | `stats.go:913` `CompetitionStats` (avg goals/match, home/away win rates, biggest wins, best home/away records); `competition_stats` tool |
| R11 | Head-to-head between two teams | ✓ implemented | `matches.go:347` `HeadToHead`; `head_to_head` tool; BDD `TestBDDScenarioFindMatchesBetweenTwoTeams` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 69 test funcs across 6 `*_test.go` files incl. `bdd_test.go`; `test_coverage=0.738`, `defect_rate=1.0` |

No `P*` prompt requirements: the `neutral` prompt is non-prescriptive ("include tests
that demonstrate the implementation meets the requirements") — subsumed by R12.

## Build & Test

Scores read from `scores.json` — build/test NOT re-run (per skill step 2).

```text
go build ./...   → pass        (defect_rate=1.0)
go vet ./...     → clean        (per _agent_stdout.log)
gofmt -l .       → clean        (code_quality=1.0)
go test ./...    → pass, 5 pkgs (test_coverage=0.738 statement coverage)
```

Agent's own end-to-end verification (`_agent_stdout.log`): `-check` loaded 23,954
matches + 18,207 players from all 6 CSVs; stdio smoke test initialized the server,
listed 15 tools, and `competition_stats` returned correct output over the wire.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Go, incl. tests) | 7,140 |
| Go source files | 21 |
| Dependencies (go.sum lines) | 24 |
| Test functions | 69 |
| Tests effective | all ran (0 skipped in this environment) |
| Skip ratio | 0% effective (3 conditional data guards present) |
| MCP tools exposed | 15 |

## Findings

Full list in `findings.jsonl` (0 critical, 0 high, 0 medium, 3 low, 2 info):

1. [low] Query integration tests skip when `data/kaggle` is absent (`query_test.go:51`) — did not trigger here.
2. [low] Store integration test skips when `data/kaggle` is absent (`store_test.go:29`).
3. [low] MCP server integration test skips when `data/kaggle` is absent (`server_test.go:24`).
4. [info] `stats.go` (1184 lines) and `matches.go` (815 lines) are large; `maintainability=0.469`.
5. [info] 15 MCP tools exposed — well beyond the spec minimum (club_profile, derby detection, compare_seasons are enhancements).

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-mtp-screen/runs/agent=hermes-local_language=go_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep2"
cat scores.json          # stored mechanical scores (do not re-run build/test)
cat ../../../../REQUIREMENTS.json   # pinned 12-item checklist
grep -rnE "t\.Skip\(" . --include="*.go"   # 3 conditional data-guarded skips
find . -name '*.go' | xargs wc -l          # LOC
```
