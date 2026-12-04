# Evaluation: rest-api-crud · agent=hermes-local language=go model=Qwen3-Coder-Next-4bit stack=m80 · rep 1

## Summary

- **Factors:** language=go, agent=hermes-local, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, prompt=neutral, effort=default, stack=m80
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 9 test functions, all pass / 0 failed / 0 skipped (9 effective) — line coverage 48.5%
- **Build:** pass (from `scores.json` defect_rate=1.0; build+tests ran green)
- **Lint:** pass — code_quality=0.956, idiomatic=0.40 (stored scores)
- **Architecture:** single-module Go HTTP service (`main.go`), gorilla/mux router + database/sql over go-sqlite3; run-summary skill not invoked (trivial single-file service — permitted by skill troubleshooting)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.go:165 createBookHandler` INSERT + `main.go:347`; test `TestCreateBook` |
| R2 | GET /books lists all | ✓ implemented | `main.go:75 listBooksHandler` + `main.go:346`; test `TestListBooks` |
| R3 | GET /books ?author= filter | ✓ implemented | `main.go:82-104` `WHERE author LIKE ?`; filter branch in `TestListBooks` |
| R4 | GET /books/{id} by id (404 if absent) | ✓ implemented | `main.go:135 getBookHandler`, 404 at `main.go:149`; tests `TestGetBook`, `TestGetBookNotFound` |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.go:218 updateBookHandler`; test `TestUpdateBook` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.go:297 deleteBookHandler`; test `TestDeleteBook` |
| R7 | Data in SQLite | ✓ implemented | `main.go:15` go-sqlite3, `main.go:47` `sql.Open("sqlite3","./books.db")`, schema `main.go:52-61` |
| R8 | JSON responses + status codes | ✓ implemented | `json.NewEncoder(...).Encode` throughout; 201/200/404/400/500 (e.g. `main.go:213`, `141`, `150`) |
| R9 | Validation: title & author required | ✓ implemented | `main.go:176-185`; test `TestCreateBookValidation` |
| R10 | GET /health | ✓ implemented | `main.go:68 healthHandler` + `main.go:345`; test `TestHealthCheck` |
| R11 | README with setup/run | ✓ implemented | `README.md` install/run/test sections |
| R12 | ≥3 tests | ✓ implemented | 9 `func Test*` in `main_test.go`; test_coverage=0.485 (>0) |

## Build & Test

Not re-run — stored mechanical scores used per skill (fast path via `scores.json`):

```text
scores.json: defect_rate=1.0  => build + tests passed
             test_coverage=0.485 (line coverage)
             code_quality=0.9556  idiomatic=0.40  maintainability=0.8699
_agent_stdout.log: "All tests pass and build succeeds."
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 698 (main.go 371 + main_test.go 327) |
| Files (excl .git) | 15 (incl. build artifacts) |
| Dependencies (go.sum lines) | 8 (gorilla/mux, go-sqlite3, testify) |
| Tests total | 9 |
| Tests effective | 9 |
| Skip ratio | 0% |
| Line coverage | 48.5% |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] Dead fallback code in `updateBookHandler` — `main.go:263-271` unreachable after validation at `main.go:252-261`.
2. [info] Moderate line coverage (48.5%) — DB-error branches unexercised.
3. [info] Low idiomatic score (0.40) — inert `binding:"required"` tags under mux; duplicated list-scan branches.

No critical/high/medium findings; all 12 pinned requirements implemented and verified.

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=hermes-local_effort=default_language=go_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                 # stored mechanical scores (build/test/lint)
grep -cE "^func Test" main_test.go
grep -rnE "t\.Skip\(|t\.Skipf\(" . --include="*.go"   # 0 skips
wc -l main.go main_test.go
```
