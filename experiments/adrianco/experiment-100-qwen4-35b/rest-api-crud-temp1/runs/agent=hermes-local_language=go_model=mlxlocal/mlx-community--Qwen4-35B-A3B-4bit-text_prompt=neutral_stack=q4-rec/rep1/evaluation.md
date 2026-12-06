# Evaluation: agent=hermes-local · go · Qwen4-35B-A3B-4bit · neutral · q4-rec · rep 1

## Summary

- **Factors:** language=go, model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text, agent=hermes-local, prompt=neutral, stack=q4-rec
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 22 functions (+ subtests) passed / 0 failed / 0 skipped (all effective)
- **Build:** pass (from `scores.json`: defect_rate=1.0; not re-run)
- **Lint:** pass (`code_quality`=1.0; agent reports gofmt + go vet clean)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Stored scores (`scores.json`): test_coverage=0.791, code_quality=1.0, defect_rate=1.0, maintainability=0.830, idiomatic=0.85, token_efficiency=0.0069.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `api.go:136 handleCreate` → `store.go:118 Create`; `TestCreateBook` |
| R2 | GET /books lists all | ✓ implemented | `api.go:126 handleList` → `store.go:74 List`; `TestListBooks` |
| R3 | GET /books ?author= filter | ✓ implemented | `api.go:127` reads query; `store.go:77` case-insensitive WHERE; `TestListBooksFilterByAuthor` |
| R4 | GET /books/{id} single (404) | ✓ implemented | `api.go:160 handleGet`; 404 via `ErrBookNotFound`; `TestGetBook` |
| R5 | PUT /books/{id} updates | ✓ implemented | `api.go:173 handleUpdate` → `store.go:134 Update`; `TestUpdateBook` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `api.go:200 handleDelete` → `store.go:151 Delete`; `TestDeleteBook` |
| R7 | SQLite / embedded DB | ✓ implemented | `store.go:8` modernc.org/sqlite; real table + persistence |
| R8 | JSON responses + status codes | ✓ implemented | `api.go:218 writeJSON`; 201/200/204/400/404/405 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `api.go:24 validate()`; `TestCreateBookValidation` (9 cases) |
| R10 | GET /health | ✓ implemented | `api.go:122 handleHealth`; `TestHealthEndpoint` |
| R11 | README with setup/run | ✓ implemented | `README.md` Setup/Run/API/Examples with `go run .` on :8000 |
| R12 | ≥3 unit/integration tests | ✓ implemented | 22 test functions across api_test.go + store_test.go; coverage 0.791 |

Prompt factor (`prompt=neutral`): a methodology note only ("whatever approach you judge best, include tests that demonstrate the requirements") — no additional checkable P-requirements; satisfied by the passing suite.

## Build & Test

Not re-run — scores read from `scores.json` (per the evaluate-run skill: do not re-run the toolchain).

```text
scores.json: {"defect_rate": 1.0, "test_coverage": 0.791, "code_quality": 1.0, ...}
→ build + all tests passed; 79.1% statement coverage
```

Agent's own `hermes verify --json`: ok=true (build ✓, test ✓, readiness ready=true statusCode=200), gofmt clean, go vet clean (`_agent_stdout.log`). First verify attempt failed the readiness probe (app defaulted to :8080, `/` returned 404); fixed by switching default to :8000 and adding a GET `/` service index.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: main/api/store.go) | 439 |
| Lines of code (tests) | 629 |
| Source files (.go) | 5 |
| Dependencies (go.sum hash lines) | 50 (direct: modernc.org/sqlite) |
| Tests total (top-level funcs) | 22 |
| Tests effective | 22 (0 skipped) |
| Skip ratio | 0% |
| Statement coverage | 79.1% |
| Build duration | not measured (not re-run) |

## Findings

All informational — no missing requirements, no skipped tests, no build/test failures:

1. [info] Create returns a `Location` header (correct REST nicety beyond spec)
2. [info] Request body capped at 1 MiB (defensive hardening beyond spec)
3. [info] Root `/` route added reactively to pass the harness readiness probe (GET-only, 405+Allow otherwise)
4. [info] Statement coverage 79.1% — uncovered lines are mainly 500-error branches

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-temp1/runs/agent=hermes-local_language=go_model=mlxlocal/mlx-community--Qwen4-35B-A3B-4bit-text_prompt=neutral_stack=q4-rec/rep1"
cat scores.json                    # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json  # pinned R1–R12 checklist
grep -rnE "t\.Skip\(" . --include="*.go" | wc -l   # 0 skips
# build/test NOT re-run per evaluate-run skill; to verify independently:
# go test ./... -cover
```
