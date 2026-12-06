# Evaluation: hermes-local · go · llamacpp/Qwen4-35B-A3B · prompt=neutral · stack=q4cpp · rep 1

## Summary

- **Factors:** language=go, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 10 test functions (+11 subtests) passed / 0 failed / 0 skipped (all effective); build+tests succeeded (`defect_rate=1.0`), line coverage `test_coverage=0.678`
- **Build:** pass (from `scores.json`: `defect_rate=1.0` ⇒ build+test succeeded; not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `server.go:17,61` handleCreateBook → `store.go:50` Create; `api_test.go:74` TestCreateBook |
| R2 | GET /books lists all books | ✓ implemented | `server.go:18,75` handleListBooks → `store.go:75` List; `api_test.go:154` "list all" |
| R3 | GET /books supports ?author= filter | ✓ implemented | `server.go:76` reads `author` query; `store.go:78` case-insensitive LIKE; `api_test.go:166` filter subtests |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `server.go:19,84` handleGetBook; `store.go:66` Get → ErrBookNotFound→404 (`server.go:158`); `api_test.go:205` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `server.go:20,97` handleUpdateBook → `store.go:106` Update; `api_test.go:236` TestUpdateBook |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `server.go:21,114` handleDeleteBook → `store.go:126` Delete (204/404); `api_test.go:285` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `store.go:9,23` `modernc.org/sqlite` via `database/sql`, real table schema `store.go:31` |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `server.go:170` writeJSON sets Content-Type; 201/200/204/400/404/405 used across handlers |
| R9 | Input validation: title and author required | ✓ implemented | `server.go:38` validate() rejects empty/whitespace → 400; `api_test.go:108` TestCreateBookValidation (8 cases) |
| R10 | GET /health health-check endpoint | ✓ implemented | `server.go:16,57` handleHealth → 200 `{"status":"ok"}`; `api_test.go:57` TestHealthCheck |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — setup/build/run, config, endpoints, examples, test instructions |
| R12 | At least 3 unit/integration tests | ✓ implemented | 10 test functions across `store_test.go` + `api_test.go`; `test_coverage=0.678 > 0` |

Prompt factor `neutral` prescribes no methodology ("include tests that demonstrate the
implementation meets the requirements") — no additional checkable `P*` requirements; the
tests requirement is covered by R12.

## Build & Test

Build/test were **not re-run** — stored mechanical scores were read from `scores.json`
(inline-gate scores for this run):

```text
scores.json: {"code_quality": 1.0, "token_efficiency": 0.0266, "test_coverage": 0.678,
              "defect_rate": 1.0, "maintainability": 0.881, "idiomatic": 0.9}
```

- `defect_rate=1.0` ⇒ `go build` + `go test ./...` succeeded.
- `test_coverage=0.678` ⇒ tests executed; 67.8% line coverage.
- `code_quality=1.0` ⇒ lint/quality gate clean.
- Skip scan: `grep -E "t\.Skip\(|t\.Skipf\("` over `*.go` → 0 skips.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, non-test) | 416 (main 73, server 180, store 153, models 10) |
| Lines of code (tests) | 436 (api_test 327, store_test 109) |
| Files (non-build) | 6 source/test (`.go`) + README + go.mod/go.sum |
| Dependencies | 1 direct (`modernc.org/sqlite`), 10 indirect; 47 go.sum lines |
| Tests total | 10 functions (+11 subtests) |
| Tests effective | 10 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; read from scores) |

## Findings

Full list in `findings.jsonl` (1 item):

1. [info] PUT /books/{id} is a full replace — omitted fields reset to defaults. Spec-conformant and documented in README; noted only for cross-run comparison.

No requirement-missing, build, test, skip, lint, or security findings. This is a clean,
idiomatic run that fully implements the spec.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=go_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"

cat scores.json                                          # stored build/test/lint scores (do not re-run)
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # skip count = 0
grep -rhE "^func Test" . --include="*_test.go"           # test functions
# optional, fresh toolchain run (not required — scores already stored):
# go build ./... && go test ./...
```
