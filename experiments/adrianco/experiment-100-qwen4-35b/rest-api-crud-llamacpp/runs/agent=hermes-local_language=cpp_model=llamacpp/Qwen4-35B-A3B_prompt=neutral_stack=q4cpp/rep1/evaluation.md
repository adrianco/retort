# Evaluation: agent=hermes-local language=cpp model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=cpp, model=llamacpp/Qwen4-35B-A3B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list from `REQUIREMENTS.json`)
- **Tests:** 21 passed / 0 failed / 0 skipped (21 effective)
- **Build:** pass — from `scores.json` test_coverage=1.0 (build + all tests passed; not re-run)
- **Lint:** pass — code_quality=0.9833 from `scores.json`
- **Architecture:** `run-summary` skill not available in this session; brief note below
- **Findings:** 5 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 5 info) — all enhancements beyond spec

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/server.cpp:155` POST handler → `BookRepo::create` (`src/book_repo.cpp:112`); test `create_book_returns_201_with_location` |
| R2 | GET /books lists all books | ✓ implemented | `src/server.cpp:177` → `repo.list()`; test `list_books_returns_all_in_id_order` |
| R3 | GET /books ?author= filter | ✓ implemented | `src/server.cpp:179` reads `author` param → `repo.list(&author)` (`src/book_repo.cpp:160`); test `list_books_filters_by_author` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `src/server.cpp:194`; 404 path at `:197`; tests `get_book_by_id`, `get_missing_book_returns_404` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/server.cpp:208` → `BookRepo::update` (`src/book_repo.cpp:195`); tests `update_book_replaces_fields`, `update_missing_book_returns_404` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/server.cpp:232` → `BookRepo::remove` (`src/book_repo.cpp:221`); test `delete_book_removes_it` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/book_repo.cpp` uses `sqlite3` with a schema table; persistence tests `repo_data_persists_across_reopen`, `data_persists_across_server_restart` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `send_json`/`send_error` (`src/server.cpp:130`); 201/200/204/400/404/500 used across handlers |
| R9 | Validation: title and author required | ✓ implemented | `parse_book_payload` rejects empty title/author with 400 (`src/server.cpp:100-109`); test `create_book_requires_title_and_author` |
| R10 | GET /health health check | ✓ implemented | `src/server.cpp:149` returns `{"status":"ok"}` 200; test `health_check_returns_ok` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` (4.5 KB): requirements, build, run, endpoints with curl, tests |
| R12 | At least 3 unit/integration tests | ✓ implemented | 21 tests (6 repo unit + 15 HTTP integration); test_coverage=1.0 |

Prompt factor (`neutral`) prescribes no methodology and only asks for tests demonstrating the implementation — satisfied by R12; no additional P-requirements.

## Build & Test

Build/test were **not re-run** — scores read from `scores.json` (inline gate output):

```text
scores.json: {"code_quality": 0.9833, "token_efficiency": 0.4217,
              "test_coverage": 1.0, "defect_rate": 0.9996,
              "maintainability": 0.3424, "idiomatic": 0.8}
```

```text
test_coverage=1.0  ⇒  cmake build succeeded + all 21 tests passed
README-reported:   21/21 tests passing (6 repo + 15 HTTP integration), 0 skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src + tests, excl. third_party) | 1383 |
| Files (src, tests, CMakeLists, README) | 12 |
| Dependencies | 2 vendored headers (cpp-httplib, nlohmann/json) + system SQLite3 |
| Tests total | 21 |
| Tests effective | 21 |
| Skip ratio | 0% |
| Build duration | not re-run (gate: pass) |

## Architecture (brief)

`run-summary` skill is not registered in this session, so no `summary/index.md` was
generated. In short: a three-layer C++17 service — `main.cpp` (CLI/arg parsing +
server bootstrap) → `server.cpp` (`setup_book_routes`: HTTP routing, JSON
serialization, request validation on cpp-httplib) → `book_repo.cpp` (`BookRepo`:
SQLite persistence with prepared statements, mutex-guarded for the httplib thread
pool). `Book` is a plain struct with optional `year`/`isbn`. Tests use a small
custom harness (`test_support.h`) with a `TestServer` fixture that boots the real
server on an ephemeral port against a throwaway DB.

## Findings

All 5 findings are `info`-level enhancements beyond spec (full list in `findings.jsonl`):

1. [info] POST /books sets a `Location` header to the new resource
2. [info] Non-numeric/non-positive `{id}` → 400; absent → 404 (distinguishes malformed vs missing)
3. [info] `?author=` filter is case-insensitive and escapes LIKE metacharacters
4. [info] SQLite access is parameterized and mutex-guarded for the thread pool
5. [info] Persistence verified across process/server restart, not just in-memory

No requirement gaps, build/test failures, skipped tests, or security concerns found.

## Reproduce

```bash
cd "experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud-llamacpp/runs/agent=hermes-local_language=cpp_model=llamacpp/Qwen4-35B-A3B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                   # mechanical scores (not re-run)
cat ../../../../REQUIREMENTS.json                 # pinned 12-requirement checklist
grep -rhoE "^TEST\([a-z_0-9]+\)" tests/ | wc -l    # 21 tests
grep -rnE "DISABLED_|GTEST_SKIP|#if 0" tests/ | wc -l  # 0 skips
```
