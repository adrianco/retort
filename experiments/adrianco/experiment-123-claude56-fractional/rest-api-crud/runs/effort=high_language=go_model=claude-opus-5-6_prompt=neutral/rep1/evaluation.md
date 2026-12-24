# Evaluation: rest-api-crud effort=high_language=go_model=claude-opus-5-6_prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-opus-5-6, prompt=neutral, effort=high
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 11 top-level test functions (many table-driven subtests), all passing / 0 failed / 0 skipped
- **Build:** pass — from stored scores (`defect_rate=1.0`; not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

Scores read from `scores.json` (inline gate, not re-run): `test_coverage=0.79` (build + all tests pass; 0.79 = line coverage), `defect_rate=1.0`, `code_quality=1.0`, `maintainability=0.87`, `idiomatic=0.88`, `token_efficiency=0.106`. The `neutral` prompt factor prescribes no methodology, so it adds no `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `api.go:54 createBook` → `store.go:69 Create`; `TestCreateAndGet` |
| R2 | GET /books lists all books | ✓ implemented | `api.go:68 listBooks` → `store.go:84 List`; `TestListAndFilterByAuthor` |
| R3 | GET /books ?author= filter | ✓ implemented | `api.go:69` reads `author`; `store.go:87` `WHERE author = ? COLLATE NOCASE`; filter cases in `TestListAndFilterByAuthor` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `api.go:77 getBook`; `ErrNotFound`→404 `api.go:210`; `TestErrorStatuses` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `api.go:90 updateBook` → `store.go:128 Update`; `TestUpdateReplacesBook` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `api.go:107 deleteBook` → `store.go:136 Delete`; `TestDelete` |
| R7 | Data stored in SQLite | ✓ implemented | `store.go:9` `modernc.org/sqlite`, file-backed WAL DB; `TestDataSurvivesReopen` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `writeJSON` `api.go:218`; 201/200/204/400/404/405/413/500/503 across handlers; `TestErrorStatuses` |
| R9 | Validation: title and author required | ✓ implemented | `api.go:170-179` rejects blank/missing with 400 + field errors; `TestInvalidBodies` |
| R10 | GET /health health check | ✓ implemented | `api.go:45 health` (pings DB); `TestHealth` incl. 503 path |
| R11 | README.md with setup & run instructions | ✓ implemented | `README.md` — Setup/run, Test, Endpoints sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 11 test functions in `api_test.go`; `test_coverage=0.79 > 0` |

No requirements partial or missing. Enhancements beyond spec (not deductions): graceful shutdown + server timeouts (`main.go`), 1 MiB request body cap, strict JSON decoding (rejects trailing data / wrong types), SQL-injection test case, concurrency test (`TestConcurrentCreates`), opaque 500s that don't leak internals.

## Build & Test

Not re-run — stored mechanical scores used per skill policy.

```text
scores.json: defect_rate=1.0  => build + tests succeeded
             test_coverage=0.79 (all tests pass; 0.79 = line coverage)
             code_quality=1.0 (lint clean)
```

```text
go test ./...   (not executed; 11 test functions, 0 t.Skip calls)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 442 (main.go + api.go + store.go) |
| Lines of code (tests) | 299 (api_test.go) |
| Files (excl. .git) | 15 (incl. logs/caches/build metadata) |
| Dependencies (go.sum entries) | 50 |
| Tests total (functions) | 11 |
| Tests effective | 11 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (stored score, not re-run) |

## Findings

None. All 12 requirements implemented with test coverage, build and lint clean, no skipped tests.

## Reproduce

```bash
cd experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=high_language=go_model=claude-opus-5-6_prompt=neutral/rep1
cat scores.json                                   # stored mechanical scores
cat ../../../REQUIREMENTS.json                     # pinned requirement checklist
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # 0 skips
grep -rE "^func Test" *.go                          # 11 test functions
# build/tests NOT re-run: defect_rate=1.0 already proves build + tests pass
```
