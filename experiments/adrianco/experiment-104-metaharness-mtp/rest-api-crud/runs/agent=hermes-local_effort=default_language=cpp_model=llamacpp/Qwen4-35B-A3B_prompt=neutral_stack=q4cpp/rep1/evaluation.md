# Evaluation: rest-api-crud · q4cpp · rep 1

## Summary

- **Factors:** language=cpp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp, effort=default
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 24 cases passed / 0 failed / 0 skipped (24 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass — from `test_coverage=1.0` (build + all tests ran green; not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

## Requirements

Checklist is the pinned `rest-api-crud/REQUIREMENTS.json` (12 items, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/api.cpp:147 Api::createBook` → `store_.create`; `src/server.cpp:36`; 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `src/api.cpp:215 listBooks` → `store_.list` (`src/store.cpp:137`) |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/api.cpp:218-221` → `listByAuthor` (`src/store.cpp:147`, COLLATE NOCASE); `tests/test_integration.cpp:105` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/api.cpp:235 getBook`, 404 at :242; `tests/test_integration.cpp:95,150` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/api.cpp:252 updateBook` → `store_.update` (`src/store.cpp:158`); `tests/test_integration.cpp:79` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/api.cpp:346 deleteBook` → `store_.remove` (`src/store.cpp:213`), 204; `tests/test_integration.cpp:89` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/store.cpp:3 #include <sqlite3.h>`, table DDL at :73-78, WAL at :71 |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `sendJson`/`sendError` (`src/api.cpp:32-41`); 201/200/204/400/404/405 across handlers; `tests/test_integration.cpp` |
| R9 | Validation: title and author required | ✓ implemented | `src/api.cpp:153-181` reject missing/empty title/author with 400; `tests/test_integration.cpp:132-147` |
| R10 | GET /health endpoint | ✓ implemented | `src/api.cpp:141 Api::health` → `{"status":"ok"}` 200; `src/server.cpp:33`; `tests/test_integration.cpp:39` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — Requirements/Build/Run sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 24 doctest cases across `tests/test_{store,api,integration}.cpp`; `test_coverage=1.0` |

## Build & Test

Mechanical scores read from `scores.json` (computed by retort's scorers during the run);
the toolchain was **not** re-run per the evaluate-run skill.

```text
scores.json
test_coverage = 1.0   → build succeeded and all tests executed and passed
code_quality  = 1.0   → lint/quality clean
defect_rate   = 1.0   → build + test succeeded
idiomatic     = 0.88
maintainability = 0.345
token_efficiency = 0.203
```

```text
doctest test cases (grep of tests/*.cpp): 24 TEST_CASE/TEST_CASE_FIXTURE
skipped/disabled: 0
Integration coverage: /health, full CRUD lifecycle, author filter (case-insensitive),
validation + error responses (400/404/405), concurrent POSTs.
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: src + include) | 929 |
| Lines of code (tests) | 771 |
| Files (excl. third_party/build-warn/.git) | 25 |
| Dependencies | 4 vendored (cpp-httplib, nlohmann/json, doctest) + system sqlite3 |
| Tests total | 24 |
| Tests effective | 24 |
| Skip ratio | 0% |
| Build duration | not re-run (read from scores.json) |

## Findings

Top 5 by severity (full list in `findings.jsonl`) — no critical/high/medium/low findings:

1. [info] Explicit 405 method-not-allowed handling beyond spec (`src/server.cpp:49-54`)
2. [info] SQLite handle mutex-serialized with WAL + busy_timeout; concurrency test present (`src/store.cpp:71-72`, `tests/test_integration.cpp:176`)
3. [info] ?author= filter is case-insensitive exact match (`src/store.cpp:149`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=cpp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # mechanical scores (do not re-run toolchain)
cat ../../../../REQUIREMENTS.json                 # pinned 12-item checklist
grep -rhE "TEST_CASE" tests/*.cpp | wc -l         # 24 test cases
grep -rnE "skip|\.skip|doctest::skip" tests/*.cpp # 0 skips
# Optional local build (not needed for scoring): cmake -S . -B build && cmake --build build && ./build/test_bookapi
```
