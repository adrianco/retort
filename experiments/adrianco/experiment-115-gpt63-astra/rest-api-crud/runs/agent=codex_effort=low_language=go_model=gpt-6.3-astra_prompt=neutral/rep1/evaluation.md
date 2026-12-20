# Evaluation: agent=codex effort=low language=go model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=go, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective)
- **Build:** pass — from `defect_rate=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.9556` (scores.json)
- **Architecture:** single-file `net/http` service; run-summary skill not available in this session — see note below
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info — all enhancements beyond spec)

Scores read from `scores.json` (inline gate output; no re-run per skill step 2): `test_coverage=0.741`, `defect_rate=1.0`, `code_quality=0.9556`, `maintainability=0.9400`, `idiomatic=0.85`, `token_efficiency=0.0421`. `test_coverage > 0` with `defect_rate=1.0` ⇒ build compiled and all tests passed.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `main.go:79,159-189` INSERT with four fields; `TestLifecycle` main_test.go:38 |
| R2 | GET /books lists all books | ✓ implemented | `main.go:130-157` `list`; `TestList` main_test.go:64 |
| R3 | GET /books ?author= filter | ✓ implemented | `main.go:133-136` WHERE author=?; `TestList` main_test.go:68 |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `main.go:97-103`; 404 via `dbError` main.go:51-54; main_test.go:55 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `main.go:104-105,175-179` UPDATE; main_test.go:49 |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `main.go:106-113` DELETE ... RETURNING; main_test.go:54 |
| R7 | Data stored in SQLite | ✓ implemented | `main.go:15,26-40` mattn/go-sqlite3, CREATE TABLE books |
| R8 | JSON responses + correct status codes | ✓ implemented | `main.go:42-57` respond/fail set Content-Type + WriteHeader; 201/200/400/404/405/503 |
| R9 | Validation: title and author required | ✓ implemented | `main.go:166-171` trims and rejects empty → 400; `TestValidation` main_test.go:73 |
| R10 | GET /health health check | ✓ implemented | `main.go:63-74` pings DB, returns `{"status":"ok"}`; `TestHealth` main_test.go:80 |
| R11 | README with setup/run instructions | ✓ implemented | `README.md:1-29` go mod download / test / build / run, curl examples, endpoint table |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 4 tests (Lifecycle, List, Validation, Health); `test_coverage=0.741 > 0` |

No requirement is missing or partial. Enhancements beyond spec (not deductions): Location header on POST, 405 + Allow for bad methods, request-body size limit + trailing-JSON rejection, 503 on health when the DB is unreachable — see `findings.jsonl`.

## Build & Test

Not re-run (skill step 2 — scores already computed and stored in `scores.json`):

```text
defect_rate = 1.0        # build compiled + all tests passed
test_coverage = 0.741    # go test coverage fraction (tests executed)
code_quality = 0.9556
```

Test inventory (static): 4 `func Test*` in `main_test.go`, 0 `t.Skip`/`t.Skipf`. Uncovered lines (coverage 0.741) are mostly error branches (500 `dbError`, 405 method errors, 404 route-not-found), not requirement paths.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, main.go) | 199 |
| Lines of code (tests, main_test.go) | 86 |
| Files (source + docs, excl. harness artifacts) | 5 (main.go, main_test.go, go.mod, go.sum, README.md) |
| Dependencies (direct) | 1 (github.com/mattn/go-sqlite3) |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level enhancements, no defects:

1. [info] E1 — POST sets a Location header on the created resource (`main.go:186`)
2. [info] E2 — 405 Method Not Allowed with Allow header (`main.go:119-122`)
3. [info] E3 — Body size limited + trailing JSON rejected (`main.go:161-165`)
4. [info] E4 — /health returns 503 when DB ping fails (`main.go:68-70`)

## Architecture

`run-summary` skill is not available in this session; summary not generated. The code is a single-file `net/http` service: one `api` struct holding `*sql.DB`, a routing `ServeHTTP`, and `list`/`write` handlers sharing a `scan` helper and a `respond`/`fail`/`dbError` response layer. SQLite schema is created on `openDB`. No frameworks beyond the stdlib + the sqlite3 driver.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=go_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                                   # stored build/test/quality scores (no re-run)
grep -rE "t\.Skip\(|t\.Skipf\(" . --include="*.go" | wc -l   # 0 skips
grep -rE "^func Test" *.go                        # 4 tests
# optional local re-run (needs Go 1.22+ and CGO): go test ./...
```
