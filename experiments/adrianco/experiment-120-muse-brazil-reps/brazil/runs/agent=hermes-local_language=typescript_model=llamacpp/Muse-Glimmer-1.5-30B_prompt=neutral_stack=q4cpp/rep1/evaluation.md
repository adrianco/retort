# Evaluation: hermes-local / typescript / Muse-Glimmer-1.5-30B / q4cpp · rep 1

## Summary

- **Factors:** language=typescript, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 15 passed / 0 failed / 0 skipped (15 effective)
- **Build:** pass (test_coverage=1.0 from scores.json — build+tests ran and passed)
- **Lint:** pass — code_quality=0.73 from scores.json (not re-run)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Scores read from `scores.json` (inline gate; not re-run): test_coverage=1.0, defect_rate=1.0, code_quality=0.733, maintainability=0.632, idiomatic=0.72, token_efficiency=0.0065. The `neutral` prompt prescribes no methodology and adds no checkable `P*` requirements, so TASK.md / REQUIREMENTS.json is the whole spec.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/server.ts:81` handleMessage (initialize/ping/tools/list/tools/call), `TOOLS` = 18 tools; test `src/..test.ts:134` |
| R2 | Load & use datasets in data/kaggle/ | ✓ implemented | `src/data.ts:27` loadRows reads all 6 CSVs; test asserts exact row counts (`test:11`) |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/data.ts:104` searchMatches (team/homeTeam/awayTeam); test `test:44` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/data.ts:116-118` season/from/to filters; test `test:107` |
| R5 | Filter by competition | ✓ implemented | `src/data.ts:115` competition filter; canonical Brasileirão/Copa do Brasil/Libertadores (`data.ts:6`) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/data.ts:149` teamStats; test `test:55` |
| R7 | Player search by name | ✓ implemented | `src/data.ts:248` searchPlayers name (incl. initial+surname); test `test:88` |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/data.ts:248` nationality/club filters; returns overall/potential/skills (`format.ts:fmtPlayer`) |
| R9 | Season standings from match results | ✓ implemented | `src/data.ts:171` standings (computed, single-source/season); test 2019→Flamengo 90pts (`test:63`) |
| R10 | Aggregate statistics | ✓ implemented | `src/data.ts:208` competitionStats (avg goals), `:201` biggestWins, `:219` bestRecord; test `test:74` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/data.ts:135` headToHead; tool `server.ts:46`; test `test:148` |
| R12 | Automated tests covering queries | ✓ implemented | `test/soccer.test.ts` 15 node:test cases; test_coverage=1.0 |

Enhancements beyond spec (not deductions): natural-language `query` tool answering the 20 sample questions (`src/query.ts`), `derbies`, `competitions_for_team`, `last_match`, `dataset_info`, team-name alias/accent/suffix normalization, multi-format date parsing, RFC-4180 CSV parser.

## Build & Test

Not re-run — stored scores used per the evaluate-run skill (compiled/transpiled toolchain; re-running duplicates the scorer).

```text
scores.json
test_coverage = 1.0   (build + all tests passed)
defect_rate   = 1.0   (build+test succeeded)
code_quality  = 0.7333
```

```text
npm test  (per package.json: tsc build then `node --test dist/test/`)
15/15 node:test cases pass (per agent stdout + test_coverage=1.0); 0 skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 891 (src 738 + test 153) |
| Files (src + test) | 8 |
| Dependencies | 2 (dev: typescript, @types/node); 0 runtime |
| Tests total | 15 |
| Tests effective | 15 |
| Skip ratio | 0% |
| Data CSVs used | 6/6 |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Inconsistent group key in NL `bracket` handler — `src/query.ts:57` set/get keys diverge (`??` vs `?:` precedence), so per-stage counts are wrong (cosmetic; answer still substantive).
2. [info] Dead re-export `_unused` — `src/query.ts:140`.
3. [info] MCP protocol hand-rolled (no `@modelcontextprotocol/sdk`) — `src/server.ts:81`; valid zero-dependency choice, protocol correct.

No critical/high/medium findings. No missing or partial requirements.

## Reproduce

```bash
cd "experiments/adrianco/experiment-120-muse-brazil-reps/brazil/runs/agent=hermes-local_language=typescript_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/quality scores
grep -rEn "\.skip\(|xit\(|it\.todo\(" test src    # skip detection -> none
grep -cE "^test\(" test/soccer.test.ts            # 15 tests
# build+test (only if re-verifying; scores already stored):
# npm install && npm test
```
