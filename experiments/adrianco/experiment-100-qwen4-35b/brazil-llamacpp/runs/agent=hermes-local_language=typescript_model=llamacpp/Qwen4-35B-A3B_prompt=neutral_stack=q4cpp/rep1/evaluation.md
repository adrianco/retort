# Evaluation: brazil-llamacpp · typescript · Qwen4-35B-A3B · prompt=neutral · stack=q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 126 passed / 0 failed / 0 skipped (126 effective) — from agent log + scores.json `test_coverage=1.0`
- **Build:** pass — `tsc` clean (not re-run; `test_coverage=1.0` in scores.json)
- **Lint:** n/a — no linter configured; `code_quality=0.73` (scores.json)
- **Architecture:** `run-summary` skill unavailable in this environment — see module map below instead
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

Checklist pinned by `../../REQUIREMENTS.json` (constant denominator = 12). prompt=neutral adds only a soft instruction ("include tests that demonstrate the implementation meets the requirements"), satisfied by R12.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/server.ts:115 createServer` uses `McpServer` from `@modelcontextprotocol/sdk`; 17 `registerTool` + 3 `registerResource`; `src/index.ts` stdio entry |
| R2 | Loads/uses datasets in data/kaggle/ | ✓ implemented | `src/store.ts:35-42,106-110` reads all 6 CSVs via `readFileSync`+`parseCsvRecords`; no external APIs |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/queries/matches.ts:42-51 searchMatches` filters `teamMatchesQuery(home)||teamMatchesQuery(away)`; tool `search_matches` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/queries/matches.ts:36,40-41` season + `date>=from`/`date<=to`; tool args `season`,`date_from`,`date_to` |
| R5 | Filter by competition (Brasileirão/Copa do Brasil/Libertadores) | ✓ implemented | `src/server.ts:70 resolveCompetition`; competitions tagged at load `src/store.ts:87-94,195-321` |
| R6 | Team match history: W/L/D + goals for/against | ✓ implemented | `src/queries/teams.ts:61-91 aggregateRecord` returns wins/draws/losses/goalsFor/goalsAgainst; tool `team_stats` |
| R7 | Player search by name | ✓ implemented | `src/queries/players.ts:19-47 searchPlayers` accent-insensitive token match; tools `search_players`,`get_player` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/queries/players.ts:48-65` nationality/club/position/minOverall filters; `formatPlayers` emits overall/potential |
| R9 | Season standings computed from results | ✓ implemented | `src/queries/competitions.ts:25-68 getStandings` computes 3-1-0 points from matches, GD tiebreak; tool `get_standings` |
| R10 | Aggregate stats (avg goals, home vs away, biggest wins) | ✓ implemented | `src/queries/stats.ts:48-96` `leagueSummary` (avgGoalsPerMatch, home/away win rates) + `biggestWins`; tools `league_summary`,`biggest_wins` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/queries/matches.ts:74-122 headToHead` returns W/L/D + goals both sides; tool `head_to_head` |
| R12 | Automated tests covering query capabilities | ✓ implemented | `test/` 12 suites (~128 test/it), incl. `mcp-server.test.ts` over InMemoryTransport + `scenarios.test.ts` (53 asserts); `test_coverage=1.0` |

Enhancements beyond spec (not deductions): `team_form`, `team_ranking`, `team_competitions`, `season_change`, `best_venue_record`, `season_comparison`, `last_meeting`, `brazilians_at_clubs`, and 3 MCP resources.

## Build & Test

Not re-run — stored mechanical scores stand in (per evaluate-run skill §2).

```text
scores.json
{"code_quality": 0.733, "token_efficiency": 0.0077, "test_coverage": 1.0,
 "defect_rate": 1.0, "maintainability": 0.595, "idiomatic": 0.72}
# test_coverage=1.0 => npm run build (tsc) + npm test (tsc typecheck + tsx --test) all passed
```

```text
agent-reported (npm test): 126/126 tests pass
skip scan: grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" test/  -> 0 matches
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src+test .ts) | 4628 (src 3008 / test 1620) |
| Source modules | 14 (`src/`), 13 test files (`test/`) |
| Files (excl node_modules/.git/data) | 45 |
| Dependencies | 5 (2 runtime: @modelcontextprotocol/sdk, zod; 3 dev) |
| Tests total / effective | 126 / 126 |
| Skip ratio | 0% |
| Datasets loaded | 6 CSVs (~42k rows; 18.2k FIFA players) |
| API calls (agent) | 92 (10.8M input tok, mostly cache reads; 0.17M output) |

## Findings

Top items (full list in `findings.jsonl`):

1. [low] Single-letter competition aliases 'a'/'b'/'c' resolve ambiguously — `src/server.ts:74-79`
2. [info] Server ships query tools beyond spec's required capabilities (enhancement)
3. [info] Test suite comprehensive and all tests execute (R12)

No critical/high/medium findings: build+tests pass, all 12 requirements implemented with cited evidence.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/brazil-llamacpp/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (test_coverage=1.0)
cat ../../REQUIREMENTS.json                        # pinned R1-R12 checklist
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" test/   # skip scan (0)
# to re-verify from scratch (optional, not done here): npm ci && npm test
```
