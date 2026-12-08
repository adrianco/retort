# Evaluation: typescript · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 2

## Summary

- **Factors:** language=typescript, model=llamacpp/Qwen4-35B-A3B-mtp, agent=hermes-local, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 97 passed / 0 failed / 0 skipped (97 effective) — from `test_coverage=1.0`
- **Build:** pass — `test_coverage=1.0` in `scores.json` (build + all tests ran; not re-run)
- **Lint:** n/a — no linter in project; `code_quality=0.7333`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 3 info)

Scores read from `scores.json` (inline gate; no `retort.db` row for this cell):
`test_coverage=1.0`, `defect_rate=1.0`, `code_quality=0.7333`, `idiomatic=0.8`, `maintainability=0.3749`, `token_efficiency=0.0054`.

The neutral prompt (`prompts/neutral.md`) prescribes no methodology and only asks for tests — already covered by R12, so no extra `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing query tools/handlers | ✓ implemented | `src/server.ts:92` `createServer` registers 14 tools + 3 resources + 3 prompts on `McpServer` over stdio; `tests/server.test.ts` (15 tests) exercises handshake/tool-list |
| R2 | Loads/uses data/kaggle datasets | ✓ implemented | `src/datastore.ts:31-34` `readFileSync`+`parseCsvTable` over 6 CSVs present in `data/kaggle/` (42k rows); no external APIs |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/queries.ts:71` `searchMatches` with `team`/`homeTeam`/`awayTeam` filters |
| R4 | Filter by date range and/or season | ✓ implemented | `src/queries.ts:103-107` `season`, `dateFrom`, `dateTo` filters |
| R5 | Filter by competition | ✓ implemented | `competitionId` selects `matchesByCompetition`; `COMPETITION_NAMES` spans Série A/B/C, Copa do Brasil, Libertadores (`src/datastore.ts:55`) |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/queries.ts:246` `teamStats` returns `record`/`home`/`away` RecordSummary with GF/GA/points |
| R7 | Player search by name | ✓ implemented | `src/queries.ts:645-648` `searchPlayers` name substring filter over FIFA data |
| R8 | Players by nationality/club with ratings | ✓ implemented | `src/queries.ts:608-633` nationality + club filters; returns overall/potential ratings |
| R9 | Season standings computed from results | ✓ implemented | `src/queries.ts:381` `standings` builds table from matches (3pts/win), not hardcoded |
| R10 | Aggregate stats | ✓ implemented | `src/queries.ts:493` `leagueStats` (avg goals/match, home/draw/away rates, top match) + `biggestWins` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/queries.ts:134` `headToHead` returns W/D/L + goals from each side |
| R12 | Automated tests covering the queries | ✓ implemented | 97 tests across 5 files; `test_coverage=1.0` (all executed, 0 skipped) |

## Build & Test

Not re-run — stored mechanical scores used per skill policy.

```text
scores.json
test_coverage = 1.0   → build + all tests passed
defect_rate   = 1.0   → build+test succeeded
code_quality  = 0.7333
```

```text
npm test (vitest run) — reported by agent: 97/97 passing across 5 files
grep for skips/only in tests/*.ts → none
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src, 8 files) | 3,520 |
| Lines of code (tests, 5 files) | 901 |
| Files (source, excl. data/lock) | 13 |
| Dependencies (deps+devDeps) | 6 |
| Tests total | 97 |
| Tests effective | 97 |
| Skip ratio | 0% |
| Build/test signal | test_coverage=1.0 |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Large single-file modules depress maintainability — `queries.ts` 817 lines, `maintainability=0.3749`
2. [info] Natural-language question router beyond spec (`src/nlrouter.ts`)
3. [info] Cross-file match de-duplication/merging with source priority (`src/datastore.ts`)
4. [info] MCP resources + prompts provided beyond the tool spec (`src/server.ts:427-555`)

No requirement is missing or partial; no test is skipped. This is a clean, spec-complete run that also adds substantial functionality beyond the checklist.

## Reproduce

```bash
cd "experiments/adrianco/experiment-105-metaharness-hard-mtp/brazil-mtp-screen/runs/agent=hermes-local_language=typescript_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep2"
cat scores.json                                  # stored mechanical scores (build+test=1.0)
cat ../../../../REQUIREMENTS.json                # pinned 12-requirement checklist
grep -rE "(^|\s)(it|test)\(" tests/*.ts | wc -l  # 97
grep -rEn "\.skip\(|xit\(|\.only\(" tests/*.ts   # (none)
# optional re-run: npm install && npm run build && npm test
```
