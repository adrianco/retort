# Evaluation: effort=low_language=typescript_model=claude-opus-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=claude-opus-5-5, prompt=neutral, effort=low
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` (`tsc` compiles; `defect_rate=1.0`)
- **Lint:** n/a — `code_quality=0.733` from `scores.json`
- **Architecture:** single-module `node:http` server + `node:sqlite` store; summary skill unavailable
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (fixed denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `src/app.ts:54-57` INSERT + 201 |
| R2 | GET /books lists all | ✓ implemented | `src/app.ts:51` SELECT all ORDER BY id |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:48-50`; test `test/api.test.ts:38` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `src/app.ts:63-64` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:65-68` UPDATE + 200 |
| R6 | DELETE /books/{id} | ✓ implemented | `src/app.ts:69-72` DELETE + 204 |
| R7 | SQLite / embedded DB | ✓ implemented | `src/app.ts:2,17-19` `node:sqlite` DatabaseSync |
| R8 | JSON + correct status codes | ✓ implemented | `src/app.ts:22-25` + 201/200/404/400/204/405/500 |
| R9 | title & author required | ✓ implemented | `src/app.ts:6-14` `validate()`; test `test/api.test.ts:19-29` |
| R10 | GET /health | ✓ implemented | `src/app.ts:34` returns `{status:"ok"}` |
| R11 | README with setup/run | ✓ implemented | `README.md:5-23` |
| R12 | ≥ 3 tests | ✓ implemented | `test/api.test.ts` 4 tests; `test_coverage=1.0` |

## Build & Test

Scores read from `scores.json` (not re-run, per skill step 2):

```text
test_coverage = 1.0   → tsc build + all node:test tests passed
defect_rate   = 1.0   → build + test succeeded
code_quality  = 0.733
maintainability = 0.919
idiomatic     = 0.72
```

Test command (not executed): `tsc && node --test dist/test/` (`package.json`). 4 tests: health, validate, POST-rejects-invalid, full CRUD lifecycle + author filter. 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 137 (app 80, server 3, test 54) |
| Files | 3 (src/app.ts, src/server.ts, test/api.test.ts) |
| Dependencies | 2 (typescript, @types/node — both dev; zero runtime deps) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings are info-level enhancements — no defects, no missing requirements (full list in `findings.jsonl`):

1. [info] Validation exceeds spec — type checks on year/isbn (`src/app.ts:11-12`)
2. [info] ?author= filter is case-insensitive exact match (`src/app.ts:50`)
3. [info] Extra robustness: 400 on invalid JSON, 500 catch-all (`src/app.ts:39,74-76`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=typescript_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                                    # mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json                         # pinned 12-requirement checklist
grep -rE "\.skip\(|xit\(|xdescribe\(|it\.todo\(" . --include="*.ts"   # 0 skips
wc -l src/*.ts test/*.ts                            # LOC
```
