# Evaluation: cpp · Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

## Summary

- **Factors:** language=cpp, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 4 test functions passed / 0 failed / 0 skipped (4 effective) — test_coverage=1.0 from scores.json
- **Build:** pass (not re-run; test_coverage=1.0 ⇒ build + all tests passed; libbook_api_core.a present in build-warn/)
- **Lint:** pass — code_quality=1.0 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `http_server.cpp:137-143` → `book_store.cpp:73 create`; 201 |
| R2 | GET /books lists all books | ✓ implemented | `http_server.cpp:130-135` → `book_store.cpp:91 list` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `http_server.cpp:131` query_param; `book_store.cpp:93-101` LIKE filter |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `http_server.cpp:154-157`; `book_store.cpp:109 find`; 404 at :156 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `http_server.cpp:159-165`; `book_store.cpp:122 update`; 404 if no row |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `http_server.cpp:167-171`; `book_store.cpp:142 remove`; 204/404 |
| R7 | Data stored in SQLite | ✓ implemented | `book_store.cpp:54-66` sqlite3_open + CREATE TABLE books, WAL |
| R8 | JSON responses with appropriate HTTP status codes | ✓ implemented | `http_server.cpp:68-79` json/error_response; 200/201/204/400/404/405 |
| R9 | Input validation: title and author required | ✓ implemented | `http_server.cpp:83-100 parse_book_body` rejects blank/missing → 400 |
| R10 | GET /health health-check endpoint | ✓ implemented | `http_server.cpp:121-127` returns `{"status":"ok"}` 200 |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md:31-62` prerequisites, cmake build/run, tests |
| R12 | At least 3 unit/integration tests | ✓ implemented | `tests/test_books.cpp` — 4 test functions; test_coverage=1.0 |

## Build & Test

Build and tests were **not re-run** — the mechanical scores were read from `scores.json`:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.6214, "idiomatic": 0.55, "token_efficiency": 0.0111}
```

`test_coverage=1.0` ⇒ Release build + `ctest` succeeded and all tests passed (agent log reports "Clean Release build + ctest: 1/1 passed", also clean under ASan/UBSan). The static lib `libbook_api_core.a` is present under `build-warn/`.

```text
tests/test_books.cpp (main): test_json_roundtrip, test_store_crud_and_filter,
test_store_persists_to_file, test_http_integration — "All tests passed" (exit 0)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1000 (src 843 + tests 192; incl. json.hpp 298) |
| Files (source + tests) | 7 |
| Dependencies | Boost (system), SQLite3 — 2 external; JSON in-tree |
| Tests total | 4 functions (one ctest binary) |
| Tests effective | 4 |
| Skip ratio | 0% |
| Build duration | not re-run (read from scores.json) |

## Findings

No critical/high/medium findings. All 4 items are low/info (full list in `findings.jsonl`):

1. [info] Self-contained JSON parser/serializer instead of a third-party lib (nlohmann/httplib unavailable)
2. [info] ASan/UBSan-verified; agent fixed a use-after-free during development
3. [low] `?author=` uses case-insensitive substring (LIKE) match — permissive reading of the spec
4. [low] HTTP server is one-request-per-connection (Connection: close) — not a spec requirement

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=cpp_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                              # mechanical scores (build/test/lint not re-run)
grep -rinE "DISABLED_|GTEST_SKIP|SKIP\(" tests/   # 0 skips
wc -l src/*.cpp src/*.hpp tests/*.cpp        # LOC
# To actually build (not required for eval):
#   cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build && ctest --test-dir build
```
