# Evaluation: rest-api-crud · cpp / llamacpp-Qwen4-35B-A3B / q4cpp · rep 1

## Summary

- **Factors:** language=cpp, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B, prompt=neutral, effort=default, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 18 passed / 0 failed / 0 skipped (18 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (not re-run — `test_coverage=1.0` ⇒ build + tests succeeded)
- **Lint:** pass — `code_quality=1.0` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/api.cpp:236` POST handler → `Store::create` `src/store.cpp:140`; 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `src/api.cpp:266` → `Store::list` `src/store.cpp:184` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/api.cpp:268-272` reads param; `src/store.cpp:187` `WHERE author = ? COLLATE NOCASE` |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `src/api.cpp:285` → `Store::get`; 404 at `src/api.cpp:293-296` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/api.cpp:305` → `Store::update` `src/store.cpp:204` (partial update merge) |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/api.cpp:343` → `Store::remove` `src/store.cpp:241`; 204/404 |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.cpp:3` `#include <sqlite3.h>`; schema at `src/store.cpp:111-116` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `send_json`/`send_error` `src/api.cpp:42-49`; 201/200/204/400/404/405/500 used throughout |
| R9 | Input validation: title and author required | ✓ implemented | `parse_book_input(require_core=true)` `src/api.cpp:92-127` → 400; store also rejects empty `src/store.cpp:143-144` |
| R10 | GET /health health-check | ✓ implemented | `src/api.cpp:232-234` returns `{"status":"ok"}` |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` (181 lines): build, run, API, examples |
| R12 | At least 3 tests | ✓ implemented | 18 doctest TEST_CASEs (`tests/test_api.cpp` 10, `tests/test_store.cpp` 8); `test_coverage=1.0` |

No requirements missing or partial. Enhancements beyond spec surfaced as info findings (E1–E4).

## Build & Test

Build and tests were **not re-run** — retort's scorers already ran them and stored the result:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.3417, "idiomatic": 0.82, "token_efficiency": 0.1327}
```

`test_coverage=1.0` ⇒ the CMake build compiled and the full doctest binary (18 cases) passed. `defect_rate=1.0` corroborates build+test success. `code_quality=1.0` ⇒ clean lint.

Test inventory (static):

```text
tests/test_api.cpp   — 10 TEST_CASE (health, create/201+Location, validation, lenient encodings,
                        list+author filter, get missing/malformed, put partial/clear, delete, 404/405 JSON)
tests/test_store.cpp —  8 TEST_CASE (ids, get/nullopt, list+filter, update merge/clear, remove,
                        persistence across reopen, empty title/author, invalid db path)
skips/disabled       —  0 (no GTEST_SKIP / DISABLED_ / #[ignore] / .skip)
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src+include+tests) | 1404 |
| Files (excl. third_party/build artifacts) | 23 |
| Dependencies | 3 vendored single-headers (httplib, nlohmann/json, doctest) + system SQLite3 + Threads |
| Tests total | 18 |
| Tests effective | 18 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; scored upstream) |
| maintainability (scored) | 0.3417 |
| idiomatic (scored) | 0.82 |
| token_efficiency (scored) | 0.1327 |

## Findings

Top findings (full list in `findings.jsonl`) — all informational; no defects:

1. [info] E1 — Explicit 405 handling and JSON bodies for server-generated errors
2. [info] E2 — Lenient input coercion beyond spec (numeric-string year, numeric isbn)
3. [info] E3 — Thread-safe store + partial-update semantics with explicit null-clearing
4. [info] E4 — 18 tests cover all CRUD paths plus error cases (spec asked for ≥3)

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=hermes-local_effort=default_language=cpp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # stored build/test/lint scores (do not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -nE 'server\.(Get|Post|Put|Delete|Patch)\(' src/api.cpp   # routes
grep -cE 'TEST_CASE\(' tests/test_api.cpp tests/test_store.cpp  # test counts
grep -rnE 'GTEST_SKIP|DISABLED_|#\[ignore\]|\.skip' tests/      # skips (none)
```
