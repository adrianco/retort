# Evaluation: agent=hermes-local language=typescript model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list: `brazil/REQUIREMENTS.json`)
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective)
- **Build:** pass — from `test_coverage=1.0` (scores.json); not re-run
- **Lint:** n/a — `code_quality=0.733` (scores.json)
- **Architecture:** `run-summary` skill unavailable in this environment — not generated
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores read from `scores.json` (inline gate output): `test_coverage=1.0`,
`defect_rate=1.0` (⇒ build + all tests pass), `code_quality=0.733`,
`maintainability=0.608`, `idiomatic=0.8`, `token_efficiency=0.0066`.
Build/test were **not** re-run — `node_modules/` and `dist/` are archive-stripped
per `.gitignore`, and the stored scores stand in for the toolchain.

The neutral prompt factor (`prompts/neutral.md`) prescribes no methodology and
adds no checkable requirement beyond "include tests" (already R12), so there are
no `P*` prompt requirements. TASK.md's checklist is pinned in `REQUIREMENTS.json`
and used verbatim.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing query tools | ✓ implemented | `src/mcp.ts` registers 13 tools via `@modelcontextprotocol/sdk`; `src/server.ts` stdio entrypoint |
| R2 | Load & use provided CSVs in data/kaggle | ✓ implemented | `src/data.ts:126 loadDataset` reads all 6 files via `src/csv.ts`; integration test loads `data/kaggle` (`tests/soccer.test.ts:160`) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/query.ts:31 searchMatches` team/homeTeam/awayTeam filters; test `:87` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/query.ts:25 inRange` + season filter `:43`; test `:100` |
| R5 | Filter by competition (3 comps) | ✓ implemented | `src/query.ts:42` + `normalizeCompetition`; Brasileirão/Copa do Brasil/Copa Libertadores loaded in `src/data.ts`; test `:101` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/query.ts:73 teamStats`; test `:106` |
| R7 | Player search by name | ✓ implemented | `src/query.ts:182 searchPlayers` name fold; test `:140` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/query.ts:186-194` nationality/club filters return `overall`/`potential`; test `:141-144` |
| R9 | Standings computed from match results | ✓ implemented | `src/query.ts:115 standings` 3/1/0 + GD tiebreak; test asserts 2019 Flamengo champion `:173-175` |
| R10 | Aggregate statistics | ✓ implemented | `src/query.ts:159 averageGoals`, `:150 biggestWins`; test `:123` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/query.ts:53 headToHead`; test `:90` |
| R12 | Automated tests covering queries | ✓ implemented | `tests/soccer.test.ts` 17 tests, `test_coverage=1.0` |

No requirement was scored on a stub; each cites an exercised function and a test.

## Build & Test

Not re-run (stored scores used, per skill step 2). At scoring time:

```text
npm test  ==  npm run build (tsc) && node --test dist/tests/
→ test_coverage=1.0, defect_rate=1.0  ⇒  clean build + 17/17 tests pass
```

Agent's own run log (`_agent_stdout.log`) reports `17/17 pass` and a live stdio
MCP handshake returning all 13 tools — consistent with the stored scores.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, src/*.ts) | 889 |
| Lines of code (tests) | 180 |
| Source files (src/ + tests/) | 10 |
| Dependencies (declared) | 3 (@modelcontextprotocol/sdk, typescript, @types/node) |
| Tests total | 17 |
| Tests effective | 17 |
| Skip ratio | 0% |
| Agent tokens (total incl. aux) | 2,936,395 over 55 API calls |

(`cloc` unavailable; LOC from `wc -l`. The lone skip-regex hit was a false
positive — `process.exit(` matched `xit\(` in `src/cli.ts:40`; no real skips.)

## Findings

Full list in `findings.jsonl`:

1. [low] `zod` imported directly (`src/mcp.ts:8`) but not declared in `package.json` — resolves only transitively via the MCP SDK.
2. [info] 7 MCP tools beyond the required queries (best_team, derbies, compare_seasons, …) plus a smoke CLI.
3. [info] Cross-file exact-duplicate match collapsing (`src/data.ts:138`) so standings/averages count each match once.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/brazil/runs/agent=hermes-local_language=typescript_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored mechanical scores (build/test not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -rcE "\bit\(" tests/*.ts                     # 17 tests
grep -rnE "\.skip\(|xit\(|it\.todo\(" src tests   # only the process.exit false positive
# To actually rebuild: npm install && npm test   (requires network for @modelcontextprotocol/sdk + zod)
```
