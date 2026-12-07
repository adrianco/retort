# Evaluation: clojure · llamacpp/Qwen4-35B-A3B-mtp · prompt=neutral · stack=q4mtp · rep 1

## Summary

- **Factors:** language=clojure, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 8 test namespaces (49 `is` assertions across 27 `testing` blocks) / 0 failed / 0 skipped (all effective)
- **Build:** pass — test_coverage=1.0 from scores.json (build + all tests passed)
- **Lint:** pass — code_quality=1.0 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 4 info)

Scores (from `scores.json`): test_coverage=1.0, code_quality=1.0, defect_rate=1.0,
maintainability=0.947, idiomatic=0.8, token_efficiency=0.0034.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handlers.clj:90 create-book` → `db.clj:48 insert-book!`; test `handlers_test.clj:62` |
| R2 | GET /books lists all books | ✓ implemented | `handlers.clj:83 list-books` → `db.clj:64`; test `handlers_test.clj:108` |
| R3 | GET /books ?author= filter | ✓ implemented | `db.clj:69` LIKE substring (case-insensitive), wildcards escaped; test `handlers_test.clj:117` |
| R4 | GET /books/{id} single book | ✓ implemented | `handlers.clj:100 get-book`, 404 when absent; test `handlers_test.clj:131` |
| R5 | PUT /books/{id} updates | ✓ implemented | `handlers.clj:110 update-book` → `db.clj:83`; test `handlers_test.clj:148` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handlers.clj:124 delete-book` → `db.clj:94`, 204/404; test `handlers_test.clj:175` |
| R7 | SQLite / embedded DB storage | ✓ implemented | `db.clj:11 db-spec` sqlite + `org.xerial/sqlite-jdbc` in `deps.edn` |
| R8 | JSON responses + status codes | ✓ implemented | `handlers.clj:11 json-response` sets Content-Type; 201/200/204/400/404/500 used throughout |
| R9 | Validation: title & author required | ✓ implemented | `handlers.clj:24 validate-book` → 400; tests `handlers_test.clj:79-98` |
| R10 | GET /health endpoint | ✓ implemented | `handlers.clj:78 health` → `{status:ok}`; test `handlers_test.clj:55` |
| R11 | README with setup/run | ✓ implemented | `README.md` — Run / Test / env vars / endpoints documented |
| R12 | ≥ 3 unit/integration tests | ✓ implemented | 8 `deftest` in `handlers_test.clj`, 0 skipped; test_coverage=1.0 |

## Build & Test

Build/test not re-run — stored mechanical scores used per skill policy.

```text
scores.json: {"test_coverage": 1.0, "code_quality": 1.0, "defect_rate": 1.0,
              "maintainability": 0.9467, "idiomatic": 0.8,
              "token_efficiency": 0.0034}
# test_coverage=1.0 ⇒ clj -M:test built and all tests passed
```

```text
test suite: test/book_api/handlers_test.clj
  health-check, create-book, create-book-validation, list-books-and-author-filter,
  get-book-by-id, update-book, delete-book, unknown-routes-return-json-404
  8 deftest / 49 is assertions / 0 skipped
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 296 (core 61, handlers 137, db 98) |
| Lines of code (tests) | 205 |
| Files (source + tests + config/docs) | 13 |
| Dependencies | 7 runtime + 1 test (ring-mock) |
| Tests total | 8 deftest / 49 assertions |
| Tests effective | 49 (0 skipped) |
| Skip ratio | 0% |
| Build duration | not re-run (scores from scores.json) |

## Findings

Top findings (full list in `findings.jsonl`) — all info-level, no defects:

1. [info] Error handling: `wrap-exceptions` returns JSON 500 on unhandled errors (`core.clj:14`)
2. [info] LIKE wildcard escaping on `?author=` filter (`db.clj:30`)
3. [info] Transactional insert for connection-scoped `last_insert_rowid()` (`db.clj:54`)
4. [info] 8 integration tests, 0 skipped — well above the 3-test minimum

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud/runs/agent=hermes-local_language=clojure_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                  # stored mechanical scores
grep -rcE "\(deftest " test/book_api/handlers_test.clj   # test count
grep -rnE ":skip|#_\s*\(deftest" test/          # skip detection (0)
# optional full re-run (slow, not required):
clj -M:test
```
