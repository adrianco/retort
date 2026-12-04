# Evaluation: agent=codex effort=low language=objc model=gpt-6.1-terra prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=objc, model=gpt-6.1-terra, agent=codex, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 3 integration tests passed / 0 failed / 0 skipped (3 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (clang, `-fobjc-arc`) — from stored score (not re-run)
- **Lint:** pass — `code_quality=0.9556` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Prompt factor `neutral` prescribes no methodology (`prompts/neutral.md`), so it adds no checkable `P*` requirements.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `main.m:78-88` INSERT, returns 201; `tests.m:23` |
| R2 | GET /books lists all | ✓ implemented | `main.m:72-76` SELECT ... ORDER BY id; `tests.m:32` |
| R3 | GET /books ?author= filter | ✓ implemented | `main.m:67-74` WHERE author=?; `tests.m:31` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `main.m:65-66`, `fetchBook` 404; `tests.m:24,27` |
| R5 | PUT /books/{id} updates | ✓ implemented | `main.m:78-88` UPDATE, 404 on no change; `tests.m:25,34` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `main.m:90-93` DELETE, 204; `tests.m:27` |
| R7 | SQLite / embedded DB persistence | ✓ implemented | `main.m:120` sqlite3_open + CREATE TABLE; `#import <sqlite3.h>` |
| R8 | JSON responses + HTTP status codes | ✓ implemented | `main.m:12-21` respond() sets JSON + 200/201/204/400/404/405/413/500 |
| R9 | Validation: title+author required | ✓ implemented | `main.m:27-41` validBook(); `tests.m:33` rejects blank/missing (400) |
| R10 | GET /health | ✓ implemented | `main.m:59` returns `{"status":"ok"}`; `tests.m:21` |
| R11 | README with setup/run | ✓ implemented | `README.md` — make/run, env vars, endpoints, curl examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests.m` testHealth/testCRUD/testFilterAndValidation; `test_coverage=1.0` |

## Build & Test

Build and tests were **not re-run** — stored mechanical scores were used per the skill:

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.9556
 => build (clang -fobjc-arc, -framework Foundation -lsqlite3) + `make test` passed
 => tests.m prints "3 integration tests passed"
```

No skip/xfail/ignore markers in `main.m` or `tests.m` (grep count 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: main.m+tests.m) | 167 |
| Lines of code (incl. Makefile+README) | 211 |
| Files (excl. compiled binary + logs) | 10 (4 primary: main.m, tests.m, Makefile, README.md) |
| Dependencies | 2 system libs (Foundation framework, libsqlite3) |
| Tests total | 3 (effective 3) |
| Skip ratio | 0% |
| Build duration | not re-run (stored score) |

## Findings

All findings are info-level enhancements; there are no deductions:

1. [info] HTTP hardening beyond spec — 1 MiB cap, strict Content-Length, Transfer-Encoding rejection (`main.m:100-111`)
2. [info] Validation stricter than required — year range/boolean rejection, isbn type check (`main.m:27-41`)
3. [info] Tests exercise real HTTP parsing via socketpair (`tests.m:10-14`)
4. [info] `?author=` filter is exact & case-sensitive (documented) — acceptable per R3 (`main.m:72`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=codex_effort=low_language=objc_model=gpt-6.1-terra_prompt=neutral_stack=none/rep1"
cat scores.json                 # stored mechanical scores (build+test+lint)
grep -rEc "skip|xfail|Skip" main.m tests.m   # skip markers: 0
# To re-verify from scratch (optional; macOS + CLT):
make test                       # builds books + tests, runs ./tests
```
