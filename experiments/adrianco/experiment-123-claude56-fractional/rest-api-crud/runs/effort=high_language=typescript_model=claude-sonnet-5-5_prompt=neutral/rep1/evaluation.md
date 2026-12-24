# Evaluation: effort=high language=typescript model=claude-sonnet-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=typescript, model=claude-sonnet-5-5, prompt=neutral, effort=high
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 17 passed / 0 failed / 0 skipped (17 effective) — from `test_coverage=1.0` in `scores.json`
- **Build:** pass (tsc) — `test_coverage=1.0` implies build+tests succeeded (not re-run)
- **Lint:** pass — `code_quality=0.73` from `scores.json`
- **Architecture:** run-summary skill unavailable in this environment (see Findings); 4 source files — `app.ts` (routes), `db.ts` (SQLite store), `validation.ts` (payload checks), `server.ts` (bootstrap)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

Pinned checklist (`rest-api-crud/REQUIREMENTS.json`) — constant denominator across all runs.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.ts:17`, `src/db.ts:35` INSERT; test `tests/books.test.ts:23` |
| R2 | GET /books lists all books | ✓ implemented | `src/app.ts:24`, `src/db.ts:48`; test `tests/books.test.ts:62` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.ts:25`, `src/db.ts:44-46` (COLLATE NOCASE); test `tests/books.test.ts:71` |
| R4 | GET /books/{id} single, 404 if absent | ✓ implemented | `src/app.ts:32-38`; test `tests/books.test.ts:80-85` |
| R5 | PUT /books/{id} updates | ✓ implemented | `src/app.ts:40-48`, `src/db.ts:55`; test `tests/books.test.ts:94` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `src/app.ts:50-55`, `src/db.ts:62`; test `tests/books.test.ts:110` |
| R7 | Data stored in SQLite/embedded DB | ✓ implemented | `src/db.ts:1` `node:sqlite` DatabaseSync; `src/server.ts:5` file-backed `books.db` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201/200/204/400/404/500 across `src/app.ts:13-67` |
| R9 | Validation: title and author required | ✓ implemented | `src/validation.ts:24-25`; tests `tests/books.test.ts:37-48` |
| R10 | GET /health endpoint | ✓ implemented | `src/app.ts:13-15`; test `tests/books.test.ts:15` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — setup, run, endpoints, examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/books.test.ts` — 11 `it` blocks + 1 `it.each` (6 cases) = 17 cases; `test_coverage=1.0` |

No requirement is partial or missing. Beyond-spec enhancements (year/isbn format validation, malformed-JSON handling, Location header, case-insensitive filter) noted in `findings.jsonl` as info, not deductions.

## Build & Test

Not re-run — stored scores are authoritative per the evaluate-run skill.

```text
# build (tsc) + test (vitest run) — from scores.json
test_coverage = 1.0   → build succeeded and all tests passed
defect_rate   = 1.0   → build+test success
code_quality  = 0.7333
maintainability = 0.8834
idiomatic     = 0.82
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 204 (app 70, db 69, validation 48, server 17) |
| Lines of code (tests) | 116 |
| Files (excl. node_modules/.git) | 18 |
| Dependencies (prod+dev) | 8 |
| Tests total | 17 (11 `it` + 6 `it.each` cases) |
| Tests effective (passed+failed) | 17 |
| Skip ratio | 0% (grep "skip" hit was a false positive — `xit(` matched `process.exit(` in server.ts:13) |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — all info, no defects:

1. [info] Validation and error handling exceed the spec (year/isbn format, malformed JSON, Location header)
2. [info] Case-insensitive author filter (COLLATE NOCASE)
3. [info] run-summary skill unavailable in this environment — architecture read directly from 4 source files

## Reproduce

```bash
cd /Users/adriancockcroft/code/retort/experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=high_language=typescript_model=claude-sonnet-5-5_prompt=neutral/rep1
cat scores.json                 # stored build/test/lint scores (authoritative)
cat ../../../REQUIREMENTS.json   # pinned requirement checklist
grep -rEn "\.skip\(|xit\(|xdescribe\(|it\.todo\(" src tests --include="*.ts"  # skip scan (note xit( false positive)
# to actually run: npm install && npm run build && npm test
```
