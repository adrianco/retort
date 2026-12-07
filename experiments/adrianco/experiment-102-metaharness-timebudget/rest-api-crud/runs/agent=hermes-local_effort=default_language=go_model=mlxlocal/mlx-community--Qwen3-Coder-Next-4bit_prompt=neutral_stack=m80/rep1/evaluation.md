# Evaluation: rest-api-crud · go / hermes-local / Qwen3-Coder-Next-4bit (stack=m80) · rep 1

## Summary

- **Factors:** language=go, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, agent=hermes-local, prompt=neutral, effort=default, stack=m80
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective)
- **Build:** pass (defect_rate=1.0 from scores.json ⇒ build+test succeeded)
- **Lint:** pass — code_quality=0.956, maintainability=0.956 from scores.json
- **Coverage:** test_coverage=0.616 (61.6% statement coverage) from scores.json
- **Architecture:** single-file Go service (`main.go`); run-summary subagent skipped for a one-file app (see note below)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `main.go:214` createBookHandler → `main.go:252` createBook INSERT |
| R2 | GET /books lists all books | ✓ implemented | `main.go:80` listBooksHandler → `main.go:105` queryBooks |
| R3 | GET /books ?author= filter | ✓ implemented | `main.go:87-89` + `main.go:132` queryBooksByAuthor (LIKE) |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `main.go:159` getBookHandler, 404 at `main.go:173` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `main.go:273` updateBookHandler → `main.go:325` updateBook |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `main.go:347` deleteBookHandler → `main.go:374` deleteBook |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `main.go:36` sql.Open("sqlite3", "./books.db"); go-sqlite3 driver |
| R8 | JSON responses + appropriate status codes | ✓ implemented | 201 `main.go:248`, 200, 400 `main.go:234`, 404 `main.go:174`, 204 `main.go:371` |
| R9 | Validation: title & author required | ✓ implemented | `main.go:224-237` returns 400 with errors; tested `main_test.go:84` |
| R10 | GET /health endpoint | ✓ implemented | `main.go:74` healthHandler returns {"status":"healthy"}; tested `main_test.go:35` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — prerequisites, go mod tidy, go run, go test, curl examples |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 8 tests in `main_test.go`; test_coverage=0.616 > 0 |

## Build & Test

Build and test were not re-run — scores were read from `scores.json`:

```text
defect_rate   = 1.0    → go build + go test -v succeeded
test_coverage = 0.616  → 61.6% statement coverage, all 8 tests passed
code_quality  = 0.956
maintainability = 0.956
idiomatic     = 0.45
```

Tests (`main_test.go`): TestHealthHandler, TestCreateBook, TestCreateBookValidation,
TestListBooks, TestGetBook, TestUpdateBook, TestDeleteBook, TestListBooksByAuthor — 8 total, 0 skipped.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (main.go) | 384 |
| Lines of code (main_test.go) | 255 |
| README.md | 93 |
| Files (excl .git) | 15 |
| Dependencies (direct) | 2 (go-chi/chi v5, mattn/go-sqlite3) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| Coverage | 61.6% |

## Findings

All 3 findings are low/info — no correctness or conformance defects:

1. [low] Error/404/400 paths untested (coverage 61.6%) — no tests for missing/invalid id or absent-book PUT/DELETE
2. [low] `queryBooks` and `queryBooksByAuthor` are near-duplicate scan loops (maintainability nit)
3. [info] PUT requires title+author (full-replace semantics) — acceptable for spec, no change needed

## Architecture note

Single-file Go HTTP service using chi router and database/sql with the go-sqlite3 driver.
Handlers (`*Handler`) parse/validate requests and delegate to data helpers (`createBook`,
`getBookByID`, `updateBook`, `deleteBook`, `queryBooks`, `queryBooksByAuthor`). Table is
created idempotently at startup (`createTable`, `CREATE TABLE IF NOT EXISTS`). run-summary
subagent was not invoked — the whole program is one file and its structure is captured above.

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=go_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
grep -cE '^func Test' main_test.go                # 8 tests
grep -rE 't\.Skip\(|t\.Skipf\(' . --include='*.go' | wc -l   # 0 skips
```
