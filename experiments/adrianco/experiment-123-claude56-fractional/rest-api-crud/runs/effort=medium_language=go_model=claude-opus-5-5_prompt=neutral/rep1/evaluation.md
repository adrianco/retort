# Evaluation: effort=medium_language=go_model=claude-opus-5-5_prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-opus-5-5, prompt=neutral, effort=medium
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 7 passed / 0 failed / 0 skipped (7 effective)
- **Build:** pass — from `scores.json` (`defect_rate=1.0`); not re-run
- **Lint:** pass — `code_quality=1.0` from `scores.json`; not re-run
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Stored scores (`scores.json`, not re-run per skill step 2): `test_coverage=0.768`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.858`, `idiomatic=0.85`, `token_efficiency=0.0506`. `defect_rate=1.0` ⇒ build + tests passed; `test_coverage=0.768` is the coverage fraction (non-zero ⇒ tests executed). The `prompt=neutral` factor file (`prompts/neutral.md`) prescribes no methodology and adds no checkable `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handlers.go:88 createBook` → `store.go:48 Create`; `main_test.go:67` |
| R2 | GET /books lists all | ✓ implemented | `handlers.go:102 listBooks` → `store.go:58 List`; `main_test.go:116` |
| R3 | GET /books ?author= filter | ✓ implemented | `store.go:62 WHERE author = ? COLLATE NOCASE`; `main_test.go:121` |
| R4 | GET /books/{id}, 404 if absent | ✓ implemented | `handlers.go:111 getBook`, `ErrNotFound`→404; `main_test.go:170` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.go:128 updateBook` → `store.go:95 Update`; `main_test.go:83` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.go:150 deleteBook` → `store.go:104 Delete`; `main_test.go:93` |
| R7 | SQLite / embedded DB | ✓ implemented | `store.go:7 modernc.org/sqlite`, real table; `main_test.go:180 persistence` |
| R8 | JSON responses + status codes | ✓ implemented | `handlers.go:197 writeJSON`; 201/200/204/400/404/503 across handlers |
| R9 | Validation: title+author required | ✓ implemented | `handlers.go:40 validate()`; `main_test.go:134 TestValidation` |
| R10 | GET /health | ✓ implemented | `handlers.go:80 health` (pings DB); `main_test.go:52` |
| R11 | README with setup/run | ✓ implemented | `README.md` — setup, run, env vars, endpoint table |
| R12 | ≥3 tests | ✓ implemented | 7 `Test*` funcs in `main_test.go`; `test_coverage=0.768` |

## Build & Test

Not re-run — scores read from `scores.json` per skill step 2.

```text
defect_rate = 1.0    # build + all tests passed
test_coverage = 0.768  # coverage fraction (non-zero ⇒ tests executed)
code_quality = 1.0   # lint/quality
```

Test inventory (static, `grep "^func Test"`): TestHealth, TestCRUDLifecycle, TestListAndAuthorFilter, TestValidation, TestNotFoundAndBadIDs, TestPersistenceAcrossRestart, TestValidISBN. Skips detected: 0 (`grep t.Skip` → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 359 (main 26 + handlers 212 + store 121) |
| Test lines | 210 |
| Files (excl. build/logs) | ~9 source/doc (go.mod, go.sum, 3×.go, main_test.go, README.md, .gitignore, TASK.md) |
| Dependencies (go.sum lines) | 20 (all indirect — SQLite driver chain) |
| Tests total | 7 |
| Tests effective | 7 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All 4 findings are info-level (beyond-spec enhancements); no defects, gaps, or skips:

1. [info] Input hardening beyond spec — 1 MiB body cap, `DisallowUnknownFields`, single-object enforcement
2. [info] ISBN format validation + year range check added
3. [info] Case-insensitive author filter and `Location` header on create
4. [info] 7 tests, 0 skipped; persistence-across-restart covered

## Reproduce

```bash
cd "experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=medium_language=go_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json                    # pinned R1–R12 checklist
grep -rE "t\.Skip\(" . --include="*.go" | wc -l   # 0 skips
grep -rE "^func Test" main_test.go | wc -l        # 7 tests
# optional verification: go test ./...
```
