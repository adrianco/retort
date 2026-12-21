# Evaluation: clojure · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

## Summary

- **Factors:** language=clojure, model=llamacpp/Muse-Glimmer-1.5-30B-medium, agent=hermes-local, prompt=neutral, stack=q4med
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 6 passed / 0 failed / 0 skipped (6 effective; 31 assertions per README/agent log)
- **Build:** pass — from `test_coverage=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.9167` (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info)

Build/test were **not re-run**: `test_coverage=1.0` in `scores.json` ⇒ build compiled and all tests passed. (The run is not in `retort.db` — it was scored inline as a gate — so `scores.json` is the authoritative source.)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `core.clj:53` route → `handlers.clj:53 handle-create` → `db.clj:14 insert-book!` |
| R2 | GET /books lists all books | ✓ implemented | `core.clj:54` → `handlers.clj:61 handle-list` → `db.clj:35` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `handlers.clj:63` reads author param; `db.clj:24-34` LIKE filter; tested `handlers_test.clj:72` |
| R4 | GET /books/{id} returns one book (404 if absent) | ✓ implemented | `handlers.clj:66 handle-get` → `db.clj:20 get-by-id`, 404 branch at `:71` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.clj:74 handle-update` → `db.clj:38 update-book!`; tested `handlers_test.clj:77` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.clj:83 handle-delete` → `db.clj:43 delete-book!`; 204/404 tested `handlers_test.clj:87` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `db.clj:4-12` sqlite-jdbc, `CREATE TABLE books`; `deps.edn` org.xerial/sqlite-jdbc |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `handlers.clj:6-12 json-response`; 201/200/204/400/404/500 across handlers + `core.clj:45` |
| R9 | Validation: title & author required | ✓ implemented | `handlers.clj:21-48 validate-book`; tested `handlers_test.clj:49-65` |
| R10 | GET /health health check | ✓ implemented | `core.clj:52` → `handlers.clj:50 handle-health`; tested `handlers_test.clj:31` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — setup, run, env vars, tests, example curl |
| R12 | At least 3 unit/integration tests | ✓ implemented | 6 `deftest` in `test/book_api/handlers_test.clj`; `test_coverage=1.0` |

## Build & Test

Not re-run (stored scores used, per skill). Agent log confirms:

```text
clj -M:test  →  6 tests, 31 assertions, 0 failures
```

`scores.json`: `test_coverage=1.0`, `code_quality=0.9167`, `defect_rate=0.6958`, `maintainability=0.9715`, `idiomatic=0.62`, `token_efficiency=0.0043`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 202 (core 70, handlers 87, db 45) |
| Test LOC | 102 (handlers_test 95, test_runner 7) |
| Source files | 5 `.clj` |
| Dependencies | 7 (deps.edn) + 1 test-only (ring-mock) |
| Tests total | 6 |
| Tests effective | 6 |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

All findings are `info` (beyond-spec enhancements); no defects found. Full list in `findings.jsonl`:

1. [info] POST returns a `Location` header beyond spec — `handlers.clj:58-59`
2. [info] Malformed/empty JSON body handled as 400 beyond spec — `core.clj:24-35`
3. [info] `?author=` filter escapes LIKE wildcards for literal substring match — `db.clj:27-34`

## Reproduce

```bash
cd "experiments/adrianco/experiment-117-muse-rep2-effort/medium/runs/agent=hermes-local_language=clojure_model=llamacpp/Muse-Glimmer-1.5-30B-medium_prompt=neutral_stack=q4med/rep1"
cat scores.json                 # test_coverage=1.0 -> build+tests passed (authoritative; not in retort.db)
clj -M:test                     # optional re-run: 6 tests, 31 assertions, 0 failures
```
