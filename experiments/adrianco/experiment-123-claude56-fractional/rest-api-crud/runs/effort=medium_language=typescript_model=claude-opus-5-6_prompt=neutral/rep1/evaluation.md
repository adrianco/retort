# Evaluation: rest-api-crud · rep 1

## Summary

- **Factors:** language=typescript, model=claude-opus-5-6, prompt=neutral, effort=medium
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** all passed / 0 failed / 0 skipped (test_coverage=1.0 from scores.json) — ~20 effective cases
- **Build:** pass — `tsc` compiled, tests ran (test_coverage=1.0, defect_rate=1.0)
- **Lint:** pass — code_quality=0.73 (from scores.json); `tsconfig` is strict + noUnusedLocals + noUncheckedIndexedAccess
- **Architecture:** see `summary/index.md`
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info)

Scores were read from `scores.json` (inline gate output); the toolchain was **not** re-run.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `app.ts:58` → `store.ts:34 create`; test `api.test.ts:52` |
| R2 | GET /books lists all | ✓ implemented | `app.ts:51` → `store.ts:41 list`; test `api.test.ts:93` |
| R3 | GET /books ?author= filter | ✓ implemented | `app.ts:52-56`; `store.ts:45` bound param; test `api.test.ts:102` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `app.ts:65`, `found()` 404; test `api.test.ts:139,146` |
| R5 | PUT /books/{id} updates | ✓ implemented | `app.ts:68` → `store.ts:55 update`; test `api.test.ts:118` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `app.ts:72` → `store.ts:62 delete` (204); test `api.test.ts:134` |
| R7 | Data in SQLite / embedded DB | ✓ implemented | `store.ts:1` `node:sqlite` DatabaseSync + schema; persistence test `api.test.ts:162` |
| R8 | JSON + appropriate status codes | ✓ implemented | 201/200/204/400/404/503 across `app.ts`; error handler `app.ts:81` |
| R9 | Validation: title & author required | ✓ implemented | `validation.ts:15-19`; test `api.test.ts:66` |
| R10 | GET /health | ✓ implemented | `app.ts:39` pings DB, 200/503; test `api.test.ts:44` |
| R11 | README with setup/run | ✓ implemented | `README.md` — setup, env vars, endpoints, curl examples |
| R12 | ≥ 3 tests | ✓ implemented | `test/api.test.ts` ~20 cases; test_coverage=1.0 |

No `prompt`-factor file beyond `neutral`; TASK.md (pinned to REQUIREMENTS.json) is the whole spec.

## Build & Test

```text
# Not re-run — scores read from scores.json (inline gate):
#   test_coverage = 1.0   (build + all tests passed)
#   defect_rate   = 1.0
#   code_quality  = 0.733
#   maintainability = 0.851, idiomatic = 0.86
# package.json test = "npm run build && node --test dist/test/**/*.test.js"
```

Skip detection: 0 skipped tests. (`grep` for `.skip(`/`xit(` matched only `process.exit(` in
`server.ts` — false positives; no `.skip`, `xit`, `it.todo`, or `.only` in the suite.)

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source + test .ts) | 411 |
| Source files (src/) | 4 |
| Test files | 1 (~20 cases) |
| Dependencies (runtime + dev) | 4 (express, @types/express, @types/node, typescript) |
| Tests skipped | 0 |
| Skip ratio | 0% |
| Build/test | passed (test_coverage=1.0) |

## Findings

All 5 findings are informational (beyond-spec / documentation notes); none are deductions:

1. [info] E2 — file-persistence test exercises real SQLite durability (verifies R7)
2. [info] E1 — SQL-injection test proves the author filter is parameterized
3. [info] E3 — graceful shutdown + DB-pinging health check (503 on failure)
4. [info] E4 — shared validator for POST/PUT with per-field `details`
5. [info] D1 — PUT full-replace semantics documented (not PATCH)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=typescript_model=claude-opus-5-6_prompt=neutral/rep1"
cat scores.json            # stored mechanical scores (do not re-run toolchain)
cat ../../../REQUIREMENTS.json   # pinned 12-requirement checklist
# optional full run: npm install && npm test
```
