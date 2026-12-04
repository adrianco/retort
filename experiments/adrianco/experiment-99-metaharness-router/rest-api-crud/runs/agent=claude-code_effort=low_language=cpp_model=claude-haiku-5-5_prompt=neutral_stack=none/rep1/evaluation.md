# Evaluation: cpp · claude-haiku-5-5 (claude-code, effort=low, prompt=neutral, stack=none) · rep 1

## Summary

- **Factors:** language=cpp, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective)
- **Build:** pass (from `scores.json`: test_coverage=1.0 ⇒ build + all tests passed)
- **Lint:** pass (from `scores.json`: code_quality=1.0)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Scores read from `{run_dir}/scores.json` (inline-gate run; not yet in retort.db): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.90`, `idiomatic=0.82`, `token_efficiency=0.040`. Build/test/lint were **not** re-run per skill guidance.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/app.cpp:59-69` → `repository.cpp:84-94` INSERT |
| R2 | GET /books lists all books | ✓ implemented | `src/app.cpp:71-79` → `repository.cpp:106-120` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/app.cpp:72-73`; `repository.cpp:109-113` `WHERE author = ?` |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `src/app.cpp:81-89` returns 404 on `nullopt` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/app.cpp:91-105` → `repository.cpp:122-136` (404 if no row) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/app.cpp:107-114` → `repository.cpp:138-146`, 204/404 |
| R7 | Data stored in SQLite | ✓ implemented | `src/repository.cpp:6,54-78` sqlite3 open + schema |
| R8 | JSON responses + correct status codes | ✓ implemented | `app.cpp:14-24` send_json/send_error; 201/200/204/400/404/503 |
| R9 | Validation: title & author required | ✓ implemented | `src/book.cpp:49-73` → `ValidationError` → 400 at `app.cpp:66-68` |
| R10 | GET /health health check | ✓ implemented | `src/app.cpp:48-57` returns `{status, database}`, 200/503 |
| R11 | README with setup & run instructions | ✓ implemented | `README.md` — requirements, build, run, test, API, examples |
| R12 | ≥3 unit/integration tests | ✓ implemented | `tests/tests.cpp` — 8 tests; `test_coverage=1.0` ⇒ all pass |

## Build & Test

Not re-run (per skill §2 — stored mechanical scores exist). Signal taken from `scores.json`:

```text
test_coverage = 1.0   # build succeeded AND all tests executed and passed
defect_rate   = 1.0   # build + test succeeded
code_quality  = 1.0   # lint/quality gate clean
```

Test inventory (static, `tests/tests.cpp`): validation (4), repository CRUD + author filter (2), HTTP full-lifecycle + status codes (1), HTTP invalid-input 400 (1) = 8 cases, 0 skipped/disabled. The HTTP tests spin up the real server on an ephemeral port and exercise every route end-to-end.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src+tests) | 745 |
| Files (src + tests + CMake + README) | 10 |
| Dependencies | 3 (cpp-httplib, nlohmann/json, SQLite3) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |
| Build duration | not re-run |

## Findings

Full list in `findings.jsonl` (all info-level — no defects):

1. [info] Validation exceeds spec — ISBN-10/13 format, year range 0–9999, 500-char caps (`src/book.cpp:16-98`)
2. [info] Thread-safe repository with prepared statements + RAII finalize (`src/repository.cpp`)
3. [info] PUT is a full replace (requires title+author), documented in README — acceptable per spec

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=cpp_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                    # stored mechanical scores (authoritative here)
cat ../../REQUIREMENTS.json                         # pinned 12-requirement checklist
grep -cE "TEST_CASE\(" tests/tests.cpp              # 9 = 8 tests + 1 macro definition
# optional, full rebuild (NOT required — scores.json already has results):
#   cmake -S . -B build && cmake --build build && (cd build && ctest --output-on-failure)
```
