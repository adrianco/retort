# Evaluation: rest-api-crud · agent=codex effort=low language=cpp model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=cpp, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** passed (ctest: 4 cases + tests.py: 4 cases) / 0 failed / 0 skipped — effective = all
- **Build:** pass — `test_coverage=1.0`, `defect_rate=1.0` from `scores.json`
- **Lint:** pass — `code_quality=0.956` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 1 info)

Scores read from `{run_dir}/scores.json` (inline gate output); not re-run per the skill. `maintainability=0.558`, `idiomatic=0.60`, `token_efficiency=0.020`.

The neutral prompt factor adds no checkable requirements beyond "include tests that demonstrate the implementation meets the requirements" — satisfied by the 8 total tests. The `_agent_stderr.log` shows a codex approval-rejection at end-of-turn, but the build and tests completed (`test_coverage=1.0`), so it is a benign post-completion artifact, not a harness failure.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `api.hpp:115-139` INSERT; verified `tests.cpp:21`, `tests.py:test_collection` → 201 |
| R2 | GET /books lists all books | ✓ implemented | `api.hpp:94-107` SELECT * ORDER BY id; `tests.py:test_collection` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `api.hpp:95-103` parses+URL-decodes author, `author=?1`; `tests.cpp:25`, `tests.py` author query |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `api.hpp:142-145`; 404 path `tests.cpp:32`, `tests.py:test_changes` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `api.hpp:116,130-137` UPDATE; `tests.cpp:29`, `tests.py:test_changes` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `api.hpp:108-114`, 404 on missing; `tests.cpp:31`, `tests.py:test_changes` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `api.hpp:148-157` sqlite3 open + CREATE TABLE; file-backed `books.db`, restart-persistence tested `tests.py:test_changes` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | 201/200/404/400/405/500 in `api.hpp`; `main.cpp:19-23` sets `application/json` |
| R9 | Input validation: title and author required | ✓ implemented | `api.hpp:121-125` rejects missing/blank → 400; `tests.cpp:17`, `tests.py:test_validation` |
| R10 | GET /health endpoint | ✓ implemented | `api.hpp:83-84` → `{status:ok}`; `tests.cpp:15`, `tests.py:test_health` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md:1-26` deps, cmake build, ctest, curl examples |
| R12 | >= 3 unit/integration tests | ✓ implemented | 4 ctest cases (`CMakeLists.txt:14`) + 4 `tests.py` cases; `test_coverage=1.0` |

## Build & Test

Not re-run — stored scores used per skill step 2:

```text
scores.json
test_coverage=1.0   (build + all tests passed)
defect_rate=1.0     (build+test succeeded)
code_quality=0.9556
```

Test topology (`CMakeLists.txt:14`): `ctest` runs `api_tests {health,validation,collection,changes}` against in-memory SQLite. `tests.py` additionally drives the real server binary over HTTP with temporary ports/DBs, including a terminate-and-restart persistence check.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 339 (api.hpp 157, main.cpp 42, tests.cpp 33, tests.py 66, CMakeLists 16, README 25) |
| Files (excl. build artifacts) | 14 (9 excl. logs/caches/.gitignore) |
| Dependencies | Boost.json/Beast, SQLite3, Threads (system libs via find_package) |
| Tests total | 8 (4 ctest + 4 pytest) |
| Tests effective | 8 |
| Skip ratio | 0% |
| Build duration | not re-run (gate-scored) |

## Findings

Top findings (full list in `findings.jsonl`); none at or above medium:

1. [low] All request routing serialized behind one global mutex (`main.cpp:10-11`) — correct, limits DB concurrency.
2. [low] `route()` is a dense ~70-line function mixing dispatch/validation/SQL (`api.hpp:77-146`) — matches maintainability=0.56.
3. [info] `?author=` filter is exact-match only (`api.hpp:102`) — satisfies R3; noted for cross-run comparison.

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=cpp_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                 # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json  # pinned 12-requirement checklist
# full build/test (optional, not required for scoring):
cmake -S . -B build && cmake --build build && ctest --test-dir build --output-on-failure
python3 tests.py ./build/books
```
