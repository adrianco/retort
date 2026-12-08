# Evaluation: agent=claude-code effort=low language=objc model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=objc, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 141 passed / 0 failed / 0 skipped (141 effective) — across 42 BDD scenarios
- **Build:** pass (`make` / clang -fobjc-arc, Foundation only) — from `test_coverage=1.0` in scores.json
- **Lint:** pass — `code_quality=1.0` in scores.json (`-Wall -Wextra`, no warnings reported)
- **Architecture:** `run-summary` skill not available in this session — omitted (see note below)
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

The `prompt=neutral` factor file prescribes no methodology, so there are no additional `P*` requirements — TASK.md (via the pinned checklist) is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/SCMCPServer.m:38-81` — JSON-RPC 2.0 `initialize`/`ping`/`tools/list`/`tools/call` with correct error codes; `src/main.m:47` stdin loop |
| R2 | Loads & uses datasets in data/kaggle | ✓ implemented | `src/SCDataLoader.m:15-20` names all 6 CSVs; `:174` parses rows via `SCCSVParser`; `src/main.m:28` defaults to `data/kaggle` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/SCTools.m:206` `search_matches` with `team`/`venue`; `:326-328` filter by teamKeys + venue |
| R4 | Filter by date range and/or season | ✓ implemented | `src/SCTools.m:319-332` `date_from`/`date_to`/`season` wired into `SCMatchFilter` |
| R5 | Filter by competition (Brasileirão/Copa/Libertadores) | ✓ implemented | `src/SCTools.m:313` `CompetitionArg`; `SCCompetitions competitionIdForText:` maps competition names |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/SCTools.m:355-389` `team_record` → `SCStats recordForTeamKeys:matches:` |
| R7 | Player search by name | ✓ implemented | `src/SCTools.m:272,571` `search_players` with `name` → `SCPlayerFilter.nameContains` |
| R8 | Players by nationality/club + ratings | ✓ implemented | `src/SCTools.m:556-568` filter by nationality/club/position/min_overall; output includes Overall rating |
| R9 | Season standings computed from matches | ✓ implemented | `src/SCTools.m:430-463` `competition_standings` → `SCStats tableForMatches:` (3 pts/win, points/positions) |
| R10 | Aggregate stats (avg goals, home/away, biggest wins) | ✓ implemented | `src/SCTools.m:465-507` `competition_stats` (avg goals, home/draw/away rates, biggest wins) + `venue_ranking` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/SCTools.m:391-428` `head_to_head` → W/L/D + goals + recent matches |
| R12 | Automated tests covering the queries | ✓ implemented | `tests/` 42 scenarios, 141 assertions pass; `tests/ToolTests.m` (13), `ProtocolTests.m` (6), `IntegrationTests.m` (4) against real data; `test_coverage=1.0` |

## Build & Test

Build and test were **not re-run** — scores read from `scores.json` (inline gate output), cross-checked against the agent's own final test run in `_agent_stdout.log`.

```text
make            # clang -fobjc-arc -Wall -Wextra ... -framework Foundation  → build/brazilian-soccer-mcp
code_quality=1.0  (no lint/compile warnings)
```

```text
make test       # build/run-tests
141 passed, 0 failed
test_coverage=1.0, defect_rate=1.0
```

Integration tests run against the real `data/kaggle/` files (all 6 CSVs present), so the data-absent guard in `tests/IntegrationTests.m:38` does not trip — those scenarios execute.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src .m/.h) | 2189 |
| Lines of code (tests .m/.h) | 531 |
| Source files (src/) | 27 |
| Test files (excl fixtures) | 8 |
| Dependencies | 0 (Foundation framework only) |
| Tests total | 141 |
| Tests effective | 141 |
| Skip ratio | 0% |
| Largest file | `src/SCTools.m` (635 lines) |
| Scores | test_coverage=1.0, code_quality=1.0, defect_rate=1.0, maintainability=0.648, idiomatic=0.84, token_efficiency=0.0072 |

## Findings

Top findings (full list in `findings.jsonl`) — no defects:

1. [info] SCTools.m is 635 lines — largest file, drives the lower maintainability (0.648) score. Not a defect.
2. [info] Implements 8 tools, exceeding the required query set (adds `venue_ranking`, `squad_summary`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-routed/runs/agent=claude-code_effort=low_language=objc_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (no re-run needed)
grep -aoE "[0-9]+ passed, [0-9]+ failed" _agent_stdout.log | tail -1
# To re-verify from scratch (optional, slow):
#   make && make test
```
