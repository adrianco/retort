# Evaluation: rest-api-crud · agent=claude-code effort=low language=clojure model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

## Summary

- **Factors:** language=clojure, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, framework=unknown
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`)
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — from `test_coverage=1.0`
- **Build:** pass — not re-run (stored `test_coverage=1.0`, `defect_rate=1.0` in `scores.json`)
- **Lint:** pass — `code_quality=1.0` in `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 0 items in `findings.jsonl`

## Requirements

Pinned checklist from `rest-api-crud/REQUIREMENTS.json` (constant denominator = 12).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `src/books/app.clj:62` → `db/create-book!` (`src/books/db.clj:32`); test `create-get-and-list-books` |
| R2 | GET /books lists all books | ✓ implemented | `src/books/app.clj:66` → `db/list-books` (`src/books/db.clj:43`); test asserts count=3 |
| R3 | GET /books supports ?author= filter | ✓ implemented | `src/books/app.clj:66-68`; `db/list-books` `lower(author)=lower(?)` (`src/books/db.clj:48`); test `author=william gibson` → `["Neuromancer"]` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `src/books/app.clj:70-75` → `db/find-book`; test asserts 200 + 404 on 999999 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `src/books/app.clj:77-84` → `db/update-book!` (`src/books/db.clj:51`), 404 on miss; test `update-and-delete-books` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `src/books/app.clj:86-91` → `db/delete-book!` (`src/books/db.clj:59`); test asserts 204 then 404 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `src/books/db.clj:11` `jdbc:sqlite:`, `org.xerial/sqlite-jdbc` in `deps.edn`; `books` table `db.clj:13-19` |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `json-resp` (`app.clj:10`); 201/200/404/400/204/503 across routes |
| R9 | Validation: title and author required | ✓ implemented | `src/books/validation.clj:12-18`; test `validation-rejects-missing-required-fields` (missing title, blank author → 400) |
| R10 | GET /health health check | ✓ implemented | `src/books/app.clj:55-60` pings DB, 200/503; test `health-check` |
| R11 | README with setup and run instructions | ✓ implemented | `README.md` (prerequisites, `clojure -M:run`, env vars, `:test`) |
| R12 | At least 3 unit/integration tests | ✓ implemented | 5 `deftest` in `test/books/api_test.clj`; `test_coverage=1.0` (all ran) |

## Build & Test

Build and tests were **not re-run** — stored mechanical scores from this run's
`scores.json` stand in (per skill step 2):

```text
scores.json: {"code_quality": 1.0, "test_coverage": 1.0, "defect_rate": 1.0,
              "maintainability": 0.949, "idiomatic": 0.88, "token_efficiency": 0.0201}
```

`test_coverage=1.0` ⇒ build succeeded and all tests passed. `defect_rate=1.0`
confirms build+test success. Test command (for reference): `clojure -M:test`
(runs `books.test-runner` → `clojure.test` over `books.api-test`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only, src/) | 195 |
| Lines of code (tests, test/) | 123 |
| Files (source + tests) | 6 |
| Dependencies | 8 runtime (+1 test: ring-mock) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

None. All 12 pinned requirements are implemented and tested; build, tests, and
lint all passed (`scores.json`); no skipped/disabled tests; parameterised SQL
throughout. `findings.jsonl` is empty.

## Reproduce

```bash
cd "experiments/adrianco/experiment-99-metaharness-router/rest-api-crud/runs/agent=claude-code_effort=low_language=clojure_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat ../../../REQUIREMENTS.json                    # pinned 12-requirement checklist
grep -rn "deftest" test/books/api_test.clj        # 5 tests, 0 skips
wc -l src/books/*.clj test/books/*.clj            # LOC
# full test re-run (optional, not needed for scoring):
# clojure -M:test
```
