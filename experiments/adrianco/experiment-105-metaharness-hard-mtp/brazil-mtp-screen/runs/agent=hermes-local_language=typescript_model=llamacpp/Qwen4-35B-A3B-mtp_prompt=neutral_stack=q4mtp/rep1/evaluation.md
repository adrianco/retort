# Evaluation: typescript · llamacpp/Qwen4-35B-A3B-mtp · q4mtp · prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, stack=q4mtp, prompt=neutral
- **Status:** ok — full implementation, build + tests pass
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12); prompt instruction P1 (include tests) satisfied
- **Tests:** 103 passed / 0 failed / 0 skipped (103 effective, 19 suites)
- **Build:** pass (test_coverage=1.0 ⇒ `npm run build` + `node --test` succeeded; from `scores.json`)
- **Lint:** n/a — code_quality=0.7333 from `scores.json` (no separate linter gate)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Scores read from `scores.json` (inline gate output), not re-run:
`test_coverage=1.0, defect_rate=1.0, code_quality=0.7333, maintainability=0.4390, idiomatic=0.85, token_efficiency=0.0064`.

## Requirements

Pinned checklist from `brazil-mtp-screen/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/server.ts:75` `createServer` uses `McpServer`/`StdioServerTransport`; 13 `registerTool` calls; `tests/mcp.test.ts:111` asserts `tools.length==13` over real JSON-RPC |
| R2 | Loads/uses datasets in data/kaggle/ | ✓ implemented | `src/data.ts:58-65` maps the 6 CSVs; `readFileSync` at `data.ts:120,365`; `data/kaggle/` has all 6 files; `tests/data.test.ts` asserts real row counts |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/queries.ts:130` `searchMatches` (team/homeTeam/awayTeam/opponent); tool `search_matches` `server.ts:98` |
| R4 | Match query by date range / season | ✓ implemented | `searchMatches` season/dateFrom/dateTo (`queries.ts:130`); `server.ts:114-116` |
| R5 | Match query by competition | ✓ implemented | `resolveCompetitionFamily` (`normalize.ts`) + `family` filter across brasileirao/cup/libertadores/historic/brfootball (`queries.ts:53`) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `queries.ts:270` `teamStats` + `recordForTeam` `queries.ts:68`; tool `team_stats`; `tests/teams.test.ts` |
| R7 | Player search by name | ✓ implemented | `queries.ts:910` `searchPlayers` name + `findPlayersByName` `queries.ts:1027`; tools `search_players`/`player_details`; `tests/players.test.ts` |
| R8 | Player filter by nationality/club + ratings | ✓ implemented | `searchPlayers` nationality/club/minOverall (`queries.ts:910`); `playerStats` `queries.ts:976` |
| R9 | Season standings computed from matches | ✓ implemented | `queries.ts:417` `computeStandings` (3pts/win, tie-breaks); `tests/standings.test.ts` (2019 Flamengo 90pts) |
| R10 | Aggregate statistics | ✓ implemented | `queries.ts:585` `datasetStats` (avg goals, home/away rates, biggest wins); `tests/stats.test.ts` |
| R11 | Head-to-head between two teams | ✓ implemented | `queries.ts:212` `headToHead`; tool `head_to_head` `server.ts:152`; `tests/matches.test.ts` (Fla-Flu) |
| R12 | Automated tests covering queries | ✓ implemented | 10 test files / 103 tests, test_coverage=1.0; `tests/sample-questions.test.ts` runs all 28 spec questions |

Prompt factor (`prompts/neutral.md`): **P1** "include tests that demonstrate the implementation meets the requirements" — satisfied (see R12; `tests/mcp.test.ts` end-to-end + per-capability suites).

Enhancements beyond spec (not deductions): derby detection (`list_derbies`), relegation inference (`relegations`), team-rankings tool with 12 metrics, team-name normalization with accent folding + state-suffix handling, foreign-club caveats in FIFA extract.

## Build & Test

Not re-run — scores read from `scores.json` (inline eval gate). Agent's own verification log (`_agent_stdout.log`):

```text
npm run build  — clean
npm run typecheck — clean (src + tests)
npm test — 103 tests, 19 suites, 0 failures (~1.6s)
npm run demo — all 28 sample questions answered end-to-end
```

Skip scan: `grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\("` over tests/ → 0 matches. No skipped/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src only) | 3412 |
| Lines of code (tests) | 1186 |
| Files (excl. node_modules) | 42 |
| Dependencies (prod+dev) | 4 (@modelcontextprotocol/sdk, zod; @types/node, typescript) |
| Tests total | 103 |
| Tests effective | 103 |
| Skip ratio | 0% |
| MCP tools registered | 13 |

## Findings

Full list in `findings.jsonl`:

1. [low] queries.ts is a 1073-line module (maintainability=0.4390) — `src/queries.ts`
2. [info] Low token efficiency (0.0064) — expected for a hard task under a long local agent loop

No critical/high/medium findings. This is a clean, fully-conformant run.

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-mtp-screen/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                   # stored mechanical scores (not re-run)
grep -c registerTool src/server.ts                # 13 tools
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" tests/ ; echo "skips: $?"
# optional full re-run (slow): npm ci && npm test
```
