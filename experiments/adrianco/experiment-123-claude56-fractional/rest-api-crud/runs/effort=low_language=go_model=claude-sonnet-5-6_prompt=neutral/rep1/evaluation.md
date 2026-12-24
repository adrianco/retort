# Evaluation: effort=low_language=go_model=claude-sonnet-5-6_prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-sonnet-5-6, prompt=neutral, effort=low (agent/framework unknown)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from `test_coverage=0.738` in scores.json (build+tests ran)
- **Lint:** pass — `code_quality=1.0` in scores.json
- **Architecture:** summary skill unavailable in this session (see note below)
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

This is a clean, complete, idiomatic Go stdlib (`net/http` 1.22+ routing) + SQLite
(`modernc.org/sqlite`, pure Go) implementation. All CRUD routes, the author filter,
validation, health check, JSON error envelope, and a README are present, and every
requirement is exercised by the test suite. `code_quality=1.0`, `idiomatic=0.9`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates book (title,author,year,isbn) | ✓ implemented | `handler.go:69 create` → `store.go:57 Create`; decode/validate `handler.go:145` |
| R2 | GET /books lists all | ✓ implemented | `handler.go:83 list` → `store.go:70 List` |
| R3 | GET /books ?author= filter | ✓ implemented | `store.go:72` parameterized `author = ?1 COLLATE NOCASE`; tested `handler_test.go:77` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `handler.go:92 get` → `store.go:91 Get` → `ErrNotFound`→404 `handler.go:191` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handler.go:105 update` → `store.go:103 Update` (404 on 0 rows) |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handler.go:122 delete` → `store.go:110 Delete`; 204 |
| R7 | Data stored in SQLite | ✓ implemented | `store.go:8` `modernc.org/sqlite`; `store.go:36` CREATE TABLE books |
| R8 | JSON responses + correct status codes | ✓ implemented | `writeJSON handler.go:203`; 201/200/404/400/204/413 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `handler.go:173-186` rejects empty title/author with 400; tested `handler_test.go:107` |
| R10 | GET /health | ✓ implemented | `handler.go:61 health` (200 ok / 503); tested `handler_test.go:44` |
| R11 | README with setup & run | ✓ implemented | `README.md` setup/run/test/endpoints/curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | 4 `Test*` funcs in `handler_test.go`; `test_coverage=0.738` (>0) |

## Build & Test

Not re-run — stored scores used per skill (scores.json):

```text
test_coverage = 0.738   # build + all tests ran and passed (73.8% line coverage)
code_quality  = 1.0     # lint/quality
defect_rate   = 1.0     # build+test succeeded
idiomatic     = 0.9
maintainability = 0.785
```

Test functions: `TestHealth`, `TestCRUD`, `TestListAndAuthorFilter`, `TestErrors`
(handler_test.go). `TestErrors` alone covers 15 negative cases (bad JSON, missing
fields, oversized body→413, trailing data, bad id, wrong method→405, 404s).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (all .go, incl. tests) | 527 |
| Source LoC (main+handler+store) | ~394 |
| Files (excl. .git) | 15 |
| Dependencies (go.sum lines) | 50 (1 direct: modernc.org/sqlite) |
| Tests total (funcs) | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Line coverage | 73.8% |

## Findings

No correctness, build, test, or security findings. Two info-level notes (full list in
`findings.jsonl`):

1. [info] Error handling/hardening beyond spec — JSON 404/405 envelope, MaxBytesReader 413, trailing-data rejection.
2. [info] SQL-injection probe covered by the author-filter test; parameterized queries throughout.

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=low_language=go_model=claude-sonnet-5-6_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores
grep -rnE "^func Test" . --include="*.go"         # test functions
grep -rnE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # skips (0)
# full build+test (fallback only; not needed — scores.json present):
# go test ./...
```

Note: the `run-summary` skill is not available in this session, so no `summary/`
directory was produced. The codebase is 3 source files (`main.go` wiring/graceful
shutdown, `handler.go` HTTP layer, `store.go` SQLite persistence) + `handler_test.go`.
