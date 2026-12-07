# Evaluation: clojure · claude-haiku-5-5 · effort=low · prompt=neutral · rep 1

## Summary

- **Factors:** language=clojure, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (stored `test_coverage=1.0` ⇒ build + all tests passed)
- **Lint:** pass — not re-run (stored `code_quality=0.967`)
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Scores from `scores.json`: test_coverage=1.0, code_quality=0.9667, defect_rate=0.9197, maintainability=0.8898, idiomatic=0.85, token_efficiency=0.0160.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `handler.clj:50-52` → `db/insert!` (`db.clj:27-34`, INSERT ... RETURNING *) |
| R2 | GET /books lists all | ✓ implemented | `handler.clj:54-56` → `db/find-all` (`db.clj:39-46`) |
| R3 | GET /books ?author= filter | ✓ implemented | `handler.clj:55` reads `params "author"`; `db.clj:43-44` WHERE author = ? (exact match — see info finding) |
| R4 | GET /books/{id} single (404 if absent) | ✓ implemented | `handler.clj:58-63` → `db/find-by-id`; 404 on miss/non-numeric |
| R5 | PUT /books/{id} updates | ✓ implemented | `handler.clj:65-72` → `db/update!` (full replace — see info finding); 404 on miss |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `handler.clj:74-79` → `db/delete!`; 204 on success, 404 on miss |
| R7 | Data stored in SQLite | ✓ implemented | `db.clj:14-19` next.jdbc + sqlite-jdbc; schema `db.clj:6-12` |
| R8 | JSON responses + correct status codes | ✓ implemented | `handler.clj:11-19` json-response; 201/200/204/400/404/500/503 used throughout |
| R9 | Validation: title & author required | ✓ implemented | `validation.clj:8-28`; test `api_test.clj:61-75` asserts 400 for missing/blank |
| R10 | GET /health | ✓ implemented | `handler.clj:45-48` pings DB, 200 `{status ok}` / 503 |
| R11 | README with setup/run instructions | ✓ implemented | `README.md` — prerequisites, run (`clojure -M:run`), test, endpoints, example |
| R12 | ≥ 3 tests | ✓ implemented | `test/books/api_test.clj` — 5 deftests; `test_coverage=1.0` |

## Build & Test

Not re-run per skill guidance — mechanical scores already computed and stored.

```text
scores.json: test_coverage=1.0  ⇒  `clojure -X:test` built the project and all tests passed
scores.json: code_quality=0.9667 ⇒ lint/quality
```

Test suite (`test/books/api_test.clj`): health-test, crud-lifecycle-test (create/get/update/delete),
list-and-author-filter-test, validation-test (missing/blank/bad-year/malformed-JSON), not-found-test.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 288 (src 206, test 82) |
| Files | 5 (.clj) |
| Dependencies | 9 (deps.edn) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | not measured (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`):

1. [info] PUT /books/{id} is a full replace, not a partial update — spec-compliant, noted for comparison.
2. [info] ?author= filter is exact match only — meets spec.

No critical/high/medium/low findings. All 12 requirements implemented; build + tests pass; no skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-102-metaharness-timebudget/rest-api-crud/runs/agent=claude-code_effort=low_language=clojure_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                              # stored mechanical scores (build/test/lint)
cat ../../REQUIREMENTS.json                  # pinned 12-item checklist
find src test -name '*.clj' | xargs wc -l    # LOC
grep -rc deftest test                        # test count
# Optional full re-run (slow, not required): clojure -X:test
```
