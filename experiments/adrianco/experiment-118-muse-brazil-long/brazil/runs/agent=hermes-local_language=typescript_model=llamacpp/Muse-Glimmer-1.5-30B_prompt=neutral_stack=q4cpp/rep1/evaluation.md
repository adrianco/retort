# Evaluation: typescript · llamacpp/Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 16 passed / 0 failed / 0 skipped (16 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass (not re-run; `test_coverage=1.0` ⇒ `tsc` build + `node --test` succeeded)
- **Lint:** n/a — `code_quality=0.733` from scores.json (no linter configured in the project)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

Prompt factor `neutral` adds no checkable requirements (it only says "use whatever approach you judge best … include tests"), so the P-list is empty and R1–R12 are the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools | ✓ implemented | `src/server.ts:8` `McpServer` + 10 `registerTool`; `src/index.ts` entrypoint over `StdioServerTransport` |
| R2 | Load datasets in data/kaggle/ | ✓ implemented | `src/loaders.ts:131` `loadAll` reads 6 CSVs; all 6 present in `data/kaggle/` |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/store.ts:31` `matchFilter` matches `homeKey`/`awayKey`; `search_matches` tool |
| R4 | Filter by date range and/or season | ✓ implemented | `src/store.ts:38-41` `season`/`from`/`to` filters |
| R5 | Filter by competition (Brasileirão/Copa do Brasil/Libertadores) | ✓ implemented | `src/normalize.ts:90` `canonicalCompetition` + `competitionMatches`; loaders tag all three |
| R6 | Team W/L/D + goals for/against | ✓ implemented | `src/store.ts:74` `teamStats` returns wins/draws/losses/goalsFor/goalsAgainst/points; `team_stats` tool |
| R7 | Player search by name | ✓ implemented | `src/store.ts:143` name filter; `search_players` tool |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/store.ts:144-146` nationality/club filters; `fmtPlayer` emits overall/potential |
| R9 | Season standings computed from matches | ✓ implemented | `src/store.ts:94` `standings` aggregated from match rows; test asserts 2019 Brasileirão = 90 pts |
| R10 | Aggregate stats (avg goals, home/away, biggest wins) | ✓ implemented | `src/store.ts:115` `competitionStats` (avg goals, home/away win rate), `:108` `biggestWins` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/store.ts:50` `headToHead`; `head_to_head` tool |
| R12 | Automated tests covering query capabilities | ✓ implemented | `tests/soccer.test.ts` — 16 tests, `test_coverage=1.0` |

## Build & Test

Not re-run per the skill (stored mechanical scores authoritative). From `scores.json`:

```text
test_coverage   = 1.0    # npm run build (tsc) + node --test dist/tests/ -> all pass
defect_rate     = 1.0    # build + test succeeded
code_quality    = 0.733
maintainability = 0.704
idiomatic       = 0.65
token_efficiency= 0.0072
```

Agent self-report (`_agent_stdout.log`): "npm test: 16/16 tests pass … Live MCP probe: tools/list returns all 10 tools; ask for 'Who won the 2019 Brasileirão?' returns Flamengo 90 pts". Skip scan found 0 real skips (the lone grep hit is `.catch(` in `src/index.ts`, not a test skip).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 589 (src/*.ts) |
| Lines of code (tests) | 128 |
| Source + test files | 8 |
| Dependencies (declared) | 3 (@modelcontextprotocol/sdk + @types/node, typescript dev) |
| Tests total | 16 |
| Tests effective | 16 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Full list in `findings.jsonl`:

1. [low] `zod` imported directly in `src/server.ts:3` but not declared in package.json — resolves transitively via the MCP SDK; latent build fragility.
2. [info] Natural-language `ask` router plus `derbies`/`seasonComparison`/`bestAwayRecord`/`topScoringTeam` — enhancements beyond R1–R12.

No critical/high/medium findings: all 12 requirements implemented, build and all 16 tests pass, no skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-118-muse-brazil-long/brazil/runs/agent=hermes-local_language=typescript_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                     # stored mechanical scores (build/test not re-run)
cat ../../../../REQUIREMENTS.json    # pinned R1-R12 checklist
# optional full rebuild: npm install && npm test   # -> 16/16 pass
```
