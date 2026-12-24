# Evaluation: effort=medium_language=typescript_model=claude-sonnet-5-6_prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=claude-sonnet-5-6, prompt=neutral, effort=medium (agent/framework=unknown in stack.json)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, 12 items)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — from `test_coverage=1.0` (scores.json); not re-run
- **Lint:** n/a — `code_quality=0.7333` (scores.json); no linter configured in the project
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores read from `scores.json` (inline gate output), not re-run per the skill:
`test_coverage=1.0`, `defect_rate=1.0` (build + all tests pass), `code_quality=0.7333`,
`maintainability=0.8745`, `idiomatic=0.85`, `token_efficiency=0.0490`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/app.ts:23-28` → `validateBook`, `store.create`; 201 + Location |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:30-36` → `store.list`; `src/db.ts:25-31` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:31`, `src/db.ts:28-29` `WHERE author = ?`; test/books.test.ts:57-68 |
| R4 | GET /books/{id} single + 404 | ✓ implemented | `src/app.ts:38-43`; 404 on missing/bad id |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:45-51` → `store.update`; `src/db.ts:38-42` |
| R6 | DELETE /books/{id} | ✓ implemented | `src/app.ts:53-57`; `src/db.ts:43-45`; 204 |
| R7 | SQLite / embedded DB | ✓ implemented | `src/db.ts:1,9-16` `node:sqlite` `DatabaseSync`, real table |
| R8 | JSON + correct status codes | ✓ implemented | 201/200/204/400/404 throughout `src/app.ts` |
| R9 | title & author required | ✓ implemented | `src/validation.ts:19-22`; test/books.test.ts:71-81 |
| R10 | GET /health | ✓ implemented | `src/app.ts:18-21` returns `{status:"ok"}`, pings store |
| R11 | README with setup/run | ✓ implemented | `README.md` — setup, endpoints, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `test/books.test.ts` — 5 tests; `test_coverage=1.0` |

No partial/missing requirements; no enhancements counted as deductions.

## Build & Test

Not re-run (skill §2): mechanical scores already computed and stored in
`scores.json`. `test_coverage=1.0` ⇒ `tsc` build succeeded and all tests passed;
`defect_rate=1.0` corroborates.

```text
# package.json test script (for reference, not re-run):
tsc && node --test "dist/test/*.test.js"
# scores.json: test_coverage=1.0, defect_rate=1.0  → build + 5/5 tests pass
```

Skip scan (skill §5): 0 skipped/disabled tests across `src` and `test`
(`grep -E "\.skip\(|xit\(|xdescribe\(|it\.todo\(" = 0`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 185 (app 72, validation 42, db 55, server 16) |
| Lines of code (test) | 89 |
| Files (excl. artifacts) | 5 source/test (+ README, package.json, tsconfig, lockfile) |
| Dependencies | 4 (1 runtime: express; 3 dev: @types/express, @types/node, typescript) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| code_quality | 0.7333 |
| maintainability | 0.8745 |

## Findings

All 4 findings are info-level (no defects, no deductions):

1. [info] Strict ID validation beyond spec — `src/app.ts:12-16`
2. [info] Malformed-JSON + duplicate-query-param handling — `src/app.ts:63-69,31-34`
3. [info] No external DB driver dependency (node:sqlite) — `src/db.ts:1`
4. [info] GET /books returns full collection, no pagination (out of scope) — `src/app.ts:30-36`

## Reproduce

```bash
cd experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=typescript_model=claude-sonnet-5-6_prompt=neutral/rep1
cat scores.json                                        # mechanical scores (not re-run)
cat ../../../REQUIREMENTS.json                          # pinned 12-item checklist
grep -rEc "\.skip\(|xit\(|xdescribe\(|it\.todo\(" test src --include="*.ts"   # = 0
wc -l src/*.ts test/*.ts                                # LOC
```
