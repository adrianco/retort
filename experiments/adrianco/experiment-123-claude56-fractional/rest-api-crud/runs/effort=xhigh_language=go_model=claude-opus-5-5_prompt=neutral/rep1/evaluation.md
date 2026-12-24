# Evaluation: effort=xhigh language=go model=claude-opus-5-5 prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=claude-opus-5-5, prompt=neutral, effort=xhigh
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 28 test functions pass / 0 failed / 0 skipped (28 effective); `defect_rate=1.0` confirms build+tests passed
- **Build:** pass — not re-run (stored scores used)
- **Lint:** pass — `code_quality=1.0` from `scores.json`, 0 warnings
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Stored scores (`scores.json`): `test_coverage=0.831`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.811`, `idiomatic=0.9`. Per the skill, build/test/lint were NOT re-run — these stored scores are the build+test+lint signal.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `handlers.go:69 handleCreateBook` → `store.go:119 Create` (INSERT ... RETURNING) |
| R2 | GET /books lists all books | ✓ implemented | `handlers.go:83 handleListBooks` → `store.go:149 List` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `handlers.go:84` reads `author` query; `store.go:152-155` `WHERE author = ? COLLATE NOCASE` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `handlers.go:93 handleGetBook`; `store.go:134 Get` returns `ErrNotFound`→404 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.go:112 handleUpdateBook` → `store.go:180 Update` (full replacement) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.go:133 handleDeleteBook` → `store.go:198 Delete` (404 if 0 rows) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `store.go:12` `modernc.org/sqlite`; `store.go:46 schema`; file-backed, persists across reopen (`store_test.go`) |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `handlers.go:262 writeJSON`; 201/200/204/400/404/405/503 used throughout |
| R9 | Validation: title and author required | ✓ implemented | `validation.go:33,40` reject empty title/author → 400 (`handlers.go:163-166`) |
| R10 | GET /health health check | ✓ implemented | `handlers.go:55 handleHealth` pings DB, returns `{status,database}` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — setup, run, build, API reference, examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 28 test functions across 4 `_test.go` files; `test_coverage=0.831 > 0` |

No prompt-factor requirements: `prompts/neutral.md` only says "include tests that demonstrate the implementation meets the requirements" — satisfied by R12.

## Build & Test

Build and tests were not re-run (per evaluate-run step 2 — stored scores exist).

```text
scores.json: defect_rate=1.0  → build + tests passed
             test_coverage=0.831 → 83.1% line coverage
             code_quality=1.0 → lint clean
```

```text
go test ./...  (not re-run)
28 test functions, 0 t.Skip calls
handlers_test.go: 12  store_test.go: 7  validation_test.go: 4  main_test.go: 5
Table-driven subtests present (t.Run) in handlers/main/validation tests.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, .go non-test) | 817 (main 124, handlers 339, store 258, validation 96) |
| Lines of code (tests) | 935 |
| Files (source modules) | 4 |
| Test files | 4 |
| Dependencies (direct) | 1 (`modernc.org/sqlite`; 9 indirect) |
| Tests total (functions) | 28 |
| Tests effective | 28 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

All 3 findings are informational (no defects):

1. [info] Full HTTP+storage hardening beyond spec (405/`Allow`, body cap, graceful shutdown, serialized SQLite+WAL)
2. [info] ISBN format validation and nullable year beyond required title/author checks
3. [info] Line coverage 83.1% (all tests pass; uncovered lines are mostly unreachable error branches)

## Reproduce

```bash
cd "$(git rev-parse --show-toplevel)/experiments/adrianco/experiment-123-claude56-fractional/rest-api-crud/runs/effort=xhigh_language=go_model=claude-opus-5-5_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/lint scores (not re-run)
grep -rEn "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # => 0
grep -rEoh "func Test[A-Za-z0-9_]+" *_test.go | sort | wc -l  # => 28
# optional full re-run (slow, builds the toolchain): go test ./...
```
