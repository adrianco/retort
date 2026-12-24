# Evaluation: effort=xhigh_language=typescript_model=claude-opus-5-6_prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=claude-opus-5-6, prompt=neutral, effort=xhigh
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** all pass / 0 failed / 0 skipped (test_coverage=1.0) — 2 test files, ~30+ cases incl. parameterized loops
- **Build:** pass (test_coverage=1.0 from scores.json; `pretest` type-checks then tests)
- **Lint:** code_quality=0.73 from scores.json (no linter re-run)
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info)

Scores read from `scores.json` (inline eval gate; this run is not yet in `retort.db`):
`test_coverage=1.0, defect_rate=1.0, code_quality=0.733, maintainability=0.868, idiomatic=0.86, token_efficiency=0.048`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates (title, author, year, isbn) | ✓ implemented | `src/app.ts:53`; `repository.ts:58` INSERT RETURNING; test api.test.ts:72 |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:58`; `repository.ts:46` selectAll; test api.test.ts:165 |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:59-64`; `repository.ts:47-49` instr(fold()); test api.test.ts:175 |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `src/app.ts:66`; `found()` 404 at app.ts:33; test api.test.ts:245 |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:70`; `repository.ts:51-53` UPDATE RETURNING; test api.test.ts:199 |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:74`; `repository.ts:54,78` returns 204; test api.test.ts:227 |
| R7 | Data stored in SQLite/embedded | ✓ implemented | `src/repository.ts:3` node:sqlite DatabaseSync; persistence test repository.test.ts:8 |
| R8 | JSON responses + correct status codes | ✓ implemented | `src/app.ts` 201/200/204/400/404/415/500; README API table; tests throughout |
| R9 | Validation: title & author required | ✓ implemented | `src/validation.ts:34-46,63-64`; tests api.test.ts:94,107 |
| R10 | GET /health | ✓ implemented | `src/app.ts:43-51` (200/503 via `ping()`); test api.test.ts:55 |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` Setup/API/Layout sections |
| R12 | ≥3 unit/integration tests | ✓ implemented | 2 files, ~30+ cases; test_coverage=1.0 |

Enhancements beyond spec (not deductions): parameterized SQL + injection test, Unicode-aware author filter, 415 handling, centralized 5xx-masking error handler, graceful shutdown. See `findings.jsonl`.

## Build & Test

```text
# Not re-run — stored scores used per evaluate-run skill (scores.json present, inline gate).
pretest: tsc -p tsconfig.json   (type-check)
test:    node --test "test/**/*.test.ts"
test_coverage = 1.0  ⇒  build + all tests passed
defect_rate   = 1.0  ⇒  build + test succeeded
```

Skip scan: `grep -E "\.skip\(|xit\(|xdescribe\(|it\.todo\("` matched only `process.exit(1)` in src/server.ts (the `xit(` pattern inside `e`**`xit(`**`1)`) — **0 real skipped tests**.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 295 |
| Lines of code (tests, test/) | 292 |
| Files (non-artifact) | 18 (6 source, rest config/docs) |
| Dependencies | 4 (1 prod: express; 3 dev) |
| Tests total | ~30+ cases across 2 files |
| Tests effective | all (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; stored scores) |

## Findings

Top 5 by severity (full list in `findings.jsonl`) — all info, no issues at low or above:

1. [info] Parameterized SQL with an explicit injection test (`repository.ts`, `api.test.ts:144`)
2. [info] Unicode-aware, case-insensitive author filter via custom `fold()` SQL fn (`repository.ts:39`)
3. [info] 415 on non-JSON + centralized JSON error handler masking 5xx internals (`app.ts:23,88`)
4. [info] Graceful shutdown closing DB on SIGINT/SIGTERM (`server.ts:23`)
5. [info] ISBN uniqueness/format intentionally unvalidated (documented, `README.md:52`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=typescript_model=claude-opus-5-6_prompt=neutral/rep1"
cat scores.json                                  # stored mechanical scores (test_coverage=1.0)
cat ../../REQUIREMENTS.json                      # pinned 12-requirement checklist
grep -rnE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" src test   # skip scan (only process.exit false positives)
# To actually re-run (not required): npm install && npm test
```
