# Evaluation: agent=hermes-local language=go model=Qwen4-35B-A3B-4bit prompt=neutral stack=q4 · rep 1

## Summary

- **Factors:** language=go, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, agent=hermes-local, prompt=neutral, stack=q4
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 12 test functions (+5 subtests), 0 failed, 0 skipped (all effective)
- **Build:** pass — `defect_rate=1.0` from scores.json (build+test succeeded)
- **Lint:** pass — `code_quality=1.0` from scores.json (gofmt + go vet clean per agent log)
- **Coverage:** `test_coverage=0.732` (73.2%) from scores.json
- **Architecture:** `run-summary` skill unavailable in this environment — see Project layout in `README.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `handlers.go:53` handleCreate → `store.go:107` Store.Create; `main_test.go:89` TestCreateAndGetBook |
| R2 | GET /books lists all books | ✓ implemented | `handlers.go:41` handleList → `store.go:64` Store.List; `main_test.go:177` "all books" |
| R3 | GET /books supports ?author= filter | ✓ implemented | `store.go:67` `WHERE author = ?`; `main_test.go:185` "filtered by author" |
| R4 | GET /books/{id} returns a single book (404 if absent) | ✓ implemented | `handlers.go:74` handleGet; `store.go:98` ErrNotFound→404 `handlers.go:142`; `main_test.go:207` TestGetMissingBook |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.go:90` handleUpdate → `store.go:125` Store.Update; `main_test.go:224` TestUpdateBook |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.go:115` handleDelete → `store.go:146` Store.Delete; `main_test.go:271` TestDeleteBook |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `store.go:8` imports `github.com/mattn/go-sqlite3`; `store.go:31` NewStore opens sqlite3 + schema |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `handlers.go:170` writeJSON sets Content-Type+status; 201/200/404/400/204 across handlers |
| R9 | Input validation: title and author required | ✓ implemented | `handlers.go:159` validate(); `main_test.go:116` TestCreateBookValidation (also PUT: `main_test.go:258`) |
| R10 | GET /health health-check endpoint | ✓ implemented | `handlers.go:35` handleHealth returns `{"status":"ok"}`; `main_test.go:63` TestHealth |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md:21` Setup and run; `README.md:119` Tests section |
| R12 | At least 3 unit/integration tests | ✓ implemented | `main_test.go` 12 `func Test*`, `test_coverage=0.732 > 0` |

## Build & Test

Build/test/lint were not re-run — scores read from `scores.json` (inline eval gate).

```text
scores.json
{"code_quality": 1.0, "test_coverage": 0.732, "defect_rate": 1.0,
 "maintainability": 0.891, "idiomatic": 0.85, "token_efficiency": 0.0055}
```

```text
agent log (_agent_stdout.log): go build ./... → ok; go test ./... → ok
(12/12 test functions pass); gofmt + go vet clean; readiness 200 on /.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 705 (main 52, handlers 179, store 159, test 315) |
| Files (non-artifact) | 15 |
| Dependencies (go.sum lines) | 2 (1 direct: go-sqlite3) |
| Tests total | 12 functions (+5 subtests) |
| Tests effective | 12 (0 skipped) |
| Skip ratio | 0% |
| Coverage | 73.2% |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] Service index (GET /) and 405 method-not-allowed handling beyond spec — enhancement, not a deduction.

No requirement gaps, build/test failures, or skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=go_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4/rep1"
cat scores.json                                    # stored build/test/lint scores
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" # skip detection → 0
grep -cE "^func Test" main_test.go                 # test function count → 12
# To re-verify from scratch (optional, slow): go test ./...
```
