# Evaluation: rest-api-crud · agent=hermes-local model=Qwen3-Coder-Next-4bit lang=go stack=m80 · rep 1

## Summary

- **Factors:** language=go, model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit, agent=hermes-local, prompt=neutral, effort=default, stack=m80
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 9 passed / 0 failed / 0 skipped (9 effective)
- **Build:** pass (defect_rate=1.0 from scores.json)
- **Lint:** pass — code_quality=0.9556, maintainability=0.9128 (from scores.json); idiomatic=0.25
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

Build and test were not re-run; scores were read from `scores.json` (inline gate output). `test_coverage=0.513` is the actual Go coverage fraction (error/500 branches uncovered); `defect_rate=1.0` confirms the build compiled and all tests passed.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `main.go:149 createBook` INSERT at `main.go:166`; `main_test.go:77 TestCreateBook` |
| R2 | GET /books lists all books | ✓ implemented | `main.go:90 getAllBooks`; `main_test.go:119 TestGetAllBooks` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `main.go:97-99` `WHERE author LIKE ?`; `main_test.go:267 TestFilterByAuthor` (expects 2 of 3) |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `main.go:125 getBook`, 404 at `main.go:136`; `TestGetBookByID` + `TestGetBookByIDNotFound` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `main.go:189 updateBook` (dynamic partial update); `main_test.go:188 TestUpdateBook` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `main.go:273 deleteBook`, 404 at `main.go:285`; `TestDeleteBook` + `TestDeleteBookNotFound` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `main.go:11` go-sqlite3, `main.go:44` `sql.Open("sqlite3","./books.db")`, table at `main.go:50` |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `c.JSON` throughout; 201 `main.go:179`, 200, 404 `main.go:137`, 400 `main.go:152/158`, 500 branches |
| R9 | Validation: title and author required | ✓ implemented | binding `required,min=1` `main.go:25-26` + `TrimSpace` guards `main.go:157-164`; asserted `main_test.go:107,116` |
| R10 | GET /health health-check | ✓ implemented | `main.go:85 healthHandler`, route `main.go:320`; `main_test.go:60 TestHealthCheck` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — Setup, Running, Testing, curl examples |
| R12 | At least 3 tests, test_coverage > 0 | ✓ implemented | 9 `func Test*` in `main_test.go`; test_coverage=0.513 |

No enhancements beyond spec of note; no requirement gaps.

## Build & Test

Not re-run (read from `scores.json` per skill step 2):

```text
defect_rate = 1.0          # build compiled + all tests passed
test_coverage = 0.513      # Go coverage fraction (>0 ⇒ tests executed)
code_quality = 0.9556
maintainability = 0.9128
idiomatic = 0.25
token_efficiency = 0.0083
```

`server.log` shows the compiled server serving real requests (200 /health, 201 POST /books, 200 GET /books, 200 GET /books/1). Agent stdout reports "All 9 tests pass".

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 636 (main.go 335 + main_test.go 301) |
| Files (source) | 2 (main.go, main_test.go) + README.md, go.mod, go.sum |
| Dependencies (go.sum lines) | 91 (direct: gin, go-sqlite3, testify) |
| Tests total | 9 |
| Tests effective | 9 |
| Skip ratio | 0% |
| Build duration | not measured (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [low] POST /books response shape differs from GET/PUT (`main.go:179-185` returns gin.H, not Book)
2. [info] `migrateBookTable` is an effective no-op existence probe (`main.go:64-82`)
3. [info] test_coverage 0.513 — error/500 branches partly uncovered (not spec-required)

No critical, high, or medium findings. The run fully conforms to the pinned spec and passes the build+test gate.

## Reproduce

```bash
cd "experiments/adrianco/experiment-101-metaharness-loop2/rest-api-crud/runs/agent=hermes-local_effort=default_language=go_model=mlxlocal/mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80/rep1"
cat scores.json                                  # stored build/test/quality scores
cat ../../../REQUIREMENTS.json                   # pinned 12-requirement checklist
grep -cE '^func Test' main_test.go               # 9
grep -rE 't\.Skip' . --include='*.go' | wc -l    # 0
# build/test intentionally NOT re-run — scores.json is authoritative
```
