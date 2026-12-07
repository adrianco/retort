# Evaluation: typescript · hermes-local · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, effort=default, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (+1 prompt instruction satisfied)
- **Tests:** 54 passed / 0 failed / 0 skipped (54 effective) — from `test_coverage=1.0` in scores.json
- **Build:** pass (`test_coverage=1.0` ⇒ build+test gate passed; not re-run)
- **Lint:** n/a — `code_quality=0.733` from scores.json (no separate linter configured)
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 0 info)

Stored scores (scores.json, computed by retort's scorers — build/test/lint NOT re-run): `test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.733`, `idiomatic=0.72`, `maintainability=0.455`, `token_efficiency=0.0080`.

The `neutral` prompt factor adds one checkable instruction (P1): *"include tests that demonstrate the implementation meets the requirements."* Satisfied — 54 scenario/unit/integration tests map directly onto the spec's capabilities and sample questions.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/server.ts:createServer` registers 15 tools on `McpServer`; `src/index.ts` serves over `StdioServerTransport` |
| R2 | Load & use provided datasets in data/kaggle/ | ✓ implemented | `src/store.ts:46-51` loads all 6 CSVs via `fs.readFileSync`; `tests/query.test.ts:19` asserts every file loaded & queryable |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/query.ts:findMatches` (team/homeTeam/awayTeam); `getMatchesForTeam` with normalized+fuzzy match; tested `query.test.ts:47,95` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/query.ts:104-116` season + dateFrom/dateTo (multi-format via `normalizeDate`); tested `query.test.ts:58,77` |
| R5 | Filter by competition (Brasileirão/Copa/Libertadores) | ✓ implemented | `src/query.ts:90-103` competition filter incl. extended-label mapping; enum in `server.ts:16`; tested `query.test.ts:68,234` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/query.ts:teamStats` returns wins/draws/losses/goalsFor/goalsAgainst/winRate; tested `query.test.ts:112,120` |
| R7 | Player search by name | ✓ implemented | `src/query.ts:findPlayers` name filter; tool `find_players`; tested `query.test.ts:152,180` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/query.ts:findPlayers` nationality/club/minOverall + ratings fields; `playersByClub`; tested `query.test.ts:158,164,186` |
| R9 | Season standings computed from results | ✓ implemented | `src/query.ts:standings` 3-1-0 points computed from matches; tested `query.test.ts:209` (2019 Brasileirão → Flamengo 90 pts) |
| R10 | Aggregate stats (avg goals, home vs away, biggest wins) | ✓ implemented | `src/query.ts:leagueAverages`, `biggestWins`, `bestHomeRecord`; tested `query.test.ts:242,249,257,263` |
| R11 | Head-to-head records between two teams | ✓ implemented | `src/query.ts:headToHead` W/D/L + matches; tool `head_to_head`; tested `mcp.test.ts:88` |
| R12 | Automated tests covering query capabilities | ✓ implemented | 3 test files, 54 tests, `test_coverage=1.0`; scenario tests per capability + MCP protocol integration (`mcp.test.ts`) |

## Build & Test

Not re-run — stored scores used per the skill's "do not re-run the toolchain" rule.

```text
scores.json: {"test_coverage": 1.0, "defect_rate": 1.0, "code_quality": 0.733, ...}
# test_coverage=1.0 ⇒ `npm run build` (tsc) + `npm test` (node --test, 54 tests) passed.
```

Agent's own end-of-run report (`_agent_stdout.log`): "tsc --noEmit clean, npm run build OK, npm test 54/54 pass", plus a live stdio JSON-RPC smoke test returning correct data (2019 Brasileirão champion = Flamengo, 90 pts / 38 games).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 1478 |
| Lines of code (tests) | 592 |
| Files (source + config, excl. data/artifacts) | 20 |
| Dependencies (prod + dev) | 5 (@modelcontextprotocol/sdk, zod; +tsx, typescript, @types/node) |
| Tests total | 54 |
| Tests effective (passed+failed) | 54 |
| Skip ratio | 0% |
| API calls / output tokens (hermes) | 63 / 67.7k |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] `loadCsv()` uses CommonJS `require("node:fs")` inside an ESM (`"type":"module"`) package — `src/csv.ts:93`. Dead code (never called), so build/tests stay green, but it would throw `ReferenceError: require is not defined` if ever used. Delete it or switch to a top-level `import`.

No critical/high/medium findings. All 12 requirements implemented with real data, tests pass, no skipped/disabled tests. Lower computed sub-scores (`maintainability=0.455`, `token_efficiency=0.008`) are metric artifacts (file sizes / 4.6M input tokens over 63 cached calls), not conformance defects.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/brazil/runs/agent=hermes-local_effort=default_language=typescript_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../../../../REQUIREMENTS.json              # pinned R1–R12 checklist
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" tests/   # skip scan (0)
grep -rcE "(test|it)\(" tests/*.ts                # test counts (54)
# Optional re-verify: npm install && npm run build && npm test
```
