# Evaluation: cpp · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=cpp, model=llamacpp/Muse-Glimmer-1.5-30B-medium, agent=hermes-local, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 5 cases passed / 0 failed / 0 skipped (5 effective)
- **Build:** pass (test_coverage=1.0, defect_rate=1.0 from scores.json ⇒ build + all tests passed)
- **Lint:** pass (code_quality=1.0 from scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

## Requirements

Pinned checklist from `experiment-117.../medium/REQUIREMENTS.json` (12 items, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/server.cpp:166` POST handler → `Store::create`; test `src/tests/test_bookapi.cpp:132` 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `src/server.cpp:186`; `store.cpp:142 Store::list`; test line 143 |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/server.cpp:189` reads `author` param; `store.cpp:145` `WHERE author = ? COLLATE NOCASE`; test line 148 |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/server.cpp:202`; 404 at lines 205/211; test lines 154, 219 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/server.cpp:221` partial update; `store.cpp:168`; test line 159 |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/server.cpp:298` → `Store::remove`; 204; test line 173 |
| R7 | Data stored in SQLite | ✓ implemented | `src/store.cpp:6` `<sqlite3.h>`, schema `store.cpp:100`; persistence test line 108 |
| R8 | JSON responses + appropriate HTTP status codes | ✓ implemented | `send_json`/`send_error` `server.cpp:23-30`; 201/200/204/400/404/405/500 used throughout |
| R9 | Validation: title and author required | ✓ implemented | `required_string` `server.cpp:48` (missing/null/non-string/empty → 400); test line 186 |
| R10 | GET /health health check | ✓ implemented | `src/server.cpp:158` returns `{status:ok}`; test line 121 |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` — Requirements, Build and run, Tests, API sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 5 `TEST_CASE`s in `tests/test_bookapi.cpp`; test_coverage=1.0 |

No prompt-factor requirements: `prompt=neutral` — treated as the standard task prompt, no additional `P*` instructions.

## Build & Test

Not re-run — stored mechanical scores from `scores.json` (inline gate during `retort run`) stand in:

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.3369, "idiomatic": 0.85, "token_efficiency": 0.6632}
```

`test_coverage=1.0` ⇒ `cmake --build` succeeded and all `ctest` cases passed; `defect_rate=1.0` confirms build+test success. No skipped/disabled tests (grep for doctest/gtest skip markers → 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 887 (src 584 + include 66 + tests 237) |
| Files (src + include + tests + CMakeLists + README) | 7 |
| Dependencies | 4 vendored single-header/embedded libs (cpp-httplib, nlohmann/json, sqlite3, doctest) in `third_party/` |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run; stored scores used) |

Note: `maintainability=0.3369` and `token_efficiency=0.6632` are the lower stored sub-scores — driven largely by `server.cpp` at 326 lines — but they are derived metrics, not conformance failures, so they are not emitted as findings.

## Findings

None. All 12 pinned requirements are implemented and exercised by passing tests; build, test, and lint gates all pass; no skipped or disabled tests. `findings.jsonl` is empty (penalty_score 1.0).

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=cpp_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                       # stored mechanical scores (build/test/lint)
cat ../../../../REQUIREMENTS.json      # pinned 12-item checklist
grep -c TEST_CASE tests/test_bookapi.cpp
grep -rnE "DISABLED_|GTEST_SKIP|doctest::skip" tests/ | wc -l   # 0 skips
# Build/test NOT re-run — test_coverage=1.0 in scores.json already proves build+tests pass.
```
