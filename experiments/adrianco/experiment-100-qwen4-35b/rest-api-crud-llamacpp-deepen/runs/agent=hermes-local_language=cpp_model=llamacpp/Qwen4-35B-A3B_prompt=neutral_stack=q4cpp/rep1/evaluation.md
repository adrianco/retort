# Evaluation: Qwen4-35B-A3B_prompt=neutral_stack=q4cpp · rep 1

## Summary

- **Factors:** language=cpp, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, stack=q4cpp (framework=unknown / none — hand-rolled)
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 3 suites pass (~114 checks) / 0 failed / 0 skipped (3 effective suites)
- **Build:** pass — `test_coverage=1.0` from `scores.json` (CMake build + CTest, not re-run)
- **Lint:** pass — `code_quality=1.0` from `scores.json`; agent reports a warning-clean build
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info/enhancement)

Scores for this run (from `scores.json`, authoritative over the DB's multiple
completed rows for this cell): `test_coverage=1.0`, `code_quality=1.0`,
`defect_rate=1.0`, `maintainability=0.718`, `idiomatic=0.72`,
`token_efficiency=0.0117`. The pinned `REQUIREMENTS.json` (12 items) was used as
the fixed checklist. The `neutral` prompt factor adds no checkable requirement
beyond R12 ("include tests").

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/book_api.cpp:137` handle_create → `book_store.cpp:107` create; year/isbn optional |
| R2 | GET /books lists all books | ✓ implemented | `src/book_api.cpp:167` handle_list → `book_store.cpp:142` list |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/book_api.cpp:169` reads `author` query; `book_store.cpp:149` `WHERE author = ? COLLATE NOCASE` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/book_api.cpp:182` handle_get; 404 at :192 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/book_api.cpp:202` handle_update → `book_store.cpp:162` update; 404 at :228 |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/book_api.cpp:240` handle_delete → `book_store.cpp:188` remove; 204/404 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/book_store.cpp:73` sqlite3_open_v2; schema at :89; prepared statements throughout |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201+`Location` (:159), 200, 204, 400, 404, 405 (`http_server.cpp`); JSON via `json_dump` |
| R9 | Validation: title and author required | ✓ implemented | `src/book_store.cpp:18` validate_book; `book_api.cpp:58` required_string → 400 |
| R10 | GET /health health-check | ✓ implemented | `src/book_api.cpp:130` handle_health → `{"status":"ok"}` 200 |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — requirements, build, run, API docs, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | 3 CTest suites registered (`CMakeLists.txt:52,56,60`); `test_coverage=1.0` |

## Build & Test

Not re-run — stored mechanical scores used per skill (build/test are the slowest,
already-computed step).

```text
# build (per scores.json / agent log): CMake + CTest, clean
test_coverage = 1.0   → build succeeded AND all tests executed/passed
code_quality  = 1.0   → lint/quality clean
defect_rate   = 1.0   → build+test succeeded
```

```text
# tests (CMakeLists.txt add_test)
json         (tests/test_json.cpp,       ~28 checks)  pass
book_store   (tests/test_book_store.cpp, ~44 checks)  pass
http_api     (tests/test_http_api.cpp,   ~42 checks)  pass   # real server over sockets
0 skipped / 0 disabled (grep for DISABLED_/GTEST_SKIP/#if 0 → 0)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src only) | 1536 |
| Lines of code (tests) | 606 |
| Source files (src+tests) | 13 |
| Dependencies | 2 (SQLite3, pthreads) — no web/JSON libs |
| Test suites | 3 |
| Test suites effective | 3 |
| Skip ratio | 0% |
| Build duration | not re-run (stored score) |

## Findings

All findings are info-level enhancements; no defects, no missing/partial requirements.

1. [info] Zero-dependency hand-rolled HTTP/1.1 server and JSON parser (`src/http_server.cpp`, `src/json.cpp`)
2. [info] End-to-end HTTP tests drive a real server over raw sockets (`tests/test_http_api.cpp`)
3. [info] Input validation trims and rejects blank/typed title/author beyond spec (`src/book_store.cpp:18`, `src/book_api.cpp:58`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp-deepen/runs/agent=hermes-local_language=cpp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                         # authoritative mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json        # pinned 12-item checklist
grep -rnE "DISABLED_|GTEST_SKIP|#if 0" tests/   # confirm 0 skips
grep -nE "add_test" CMakeLists.txt       # 3 registered test suites
# optional full rebuild (slow; already scored):
# cmake -S . -B /tmp/bookapi-build && cmake --build /tmp/bookapi-build && ctest --test-dir /tmp/bookapi-build
```
