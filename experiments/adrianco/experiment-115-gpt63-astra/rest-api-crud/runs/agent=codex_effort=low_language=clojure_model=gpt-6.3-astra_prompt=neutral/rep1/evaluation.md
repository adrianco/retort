# Evaluation: rest-api-crud · agent=codex effort=low language=clojure model=gpt-6.3-astra prompt=neutral · rep 1

## Summary

- **Factors:** language=clojure, model=gpt-6.3-astra, agent=codex, effort=low, prompt=neutral
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned list `REQUIREMENTS.json`, R1–R12)
- **Tests:** 4 deftests / 13 assertions passed / 0 failed / 0 skipped (4 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass — `test_coverage=1.0` implies deps resolved, namespaces compiled, tests ran (not re-run here per skill)
- **Lint:** pass — `code_quality=0.92` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

Clean run: a single-namespace Ring/Compojure + SQLite service that implements every endpoint in the spec, validates input, returns correct JSON status codes, and ships a README plus 4 Ring-level integration tests. No spec deficiencies, no skipped tests.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `books.clj:56,43` POST → `save-book` → `INSERT … RETURNING *` 201; tested `books_test.clj:33` |
| R2 | GET /books lists all | ✓ implemented | `books.clj:51-55` `SELECT * … ORDER BY id`; tested `books_test.clj:44` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `books.clj:52-54` query-param `author` → `WHERE author=?`; tested `books_test.clj:45` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `books.clj:57-58` → `book-result` 200/404; tested `books_test.clj:34,37` |
| R5 | PUT /books/{id} updates | ✓ implemented | `books.clj:59,41` `UPDATE … RETURNING *` 200/404; tested `books_test.clj:35,38` |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `books.clj:60-61` `DELETE … RETURNING *` 200/404; tested `books_test.clj:36,39` |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `deps.edn:5` `org.xerial/sqlite-jdbc`; `books.clj:9-14` CREATE TABLE books |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `books.clj:16-18` JSON `response`; 201/200/400/404/500 across handlers |
| R9 | Validation: title & author required | ✓ implemented | `books.clj:27-28,37-38` `required?` nonblank check → 400; tested `books_test.clj:47-51` |
| R10 | GET /health health check | ✓ implemented | `books.clj:50` `{:status "ok"}` 200; tested `books_test.clj:27-28` |
| R11 | README with setup & run instructions | ✓ implemented | `README.md:1-32` install, run, test, example curl session |
| R12 | ≥3 unit/integration tests | ✓ implemented | 4 deftests (health, lifecycle, filtering, validation); `test_coverage=1.0` |

No prompt-factor requirements: `prompts/neutral.md` prescribes no methodology, so there are no `P*` items.

## Build & Test

Not re-run — skill reads stored scores. From `scores.json`:

```text
test_coverage = 1.0   → build + all tests passed (deps resolved, compiled, tests executed)
code_quality  = 0.922
defect_rate   = 0.815
maintainability = 0.643
idiomatic     = 0.75
```

Test namespace `books-test` (run via `clojure -M:test`) — 4 deftests, 13 `is` assertions, 0 skips. Each test binds a fresh app over a temp SQLite file (`books_test.clj:9-15`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 133 (books.clj 71, books_test.clj 54, deps.edn 8) |
| Files | 12 (incl. logs, caches, build meta) |
| Dependencies | 6 (deps.edn) |
| Tests total | 4 deftests / 13 assertions |
| Tests effective | 4 / 13 (0 skipped) |
| Skip ratio | 0% |
| Build duration | n/a (not re-run) |

## Findings

Top findings (full list in `findings.jsonl`) — none above info severity:

1. [info] Catch-all 404 route (`books.clj:62`) is untested
2. [info] 500 handler prints stack traces to stderr (`books.clj:66`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-115-gpt63-astra/rest-api-crud/runs/agent=codex_effort=low_language=clojure_model=gpt-6.3-astra_prompt=neutral/rep1"
cat scores.json                              # stored mechanical scores (no re-run)
grep -cE "\(deftest" books_test.clj          # 4
grep -cE "\(is " books_test.clj              # 13
grep -rnE ":disabled|#_\(deftest" --include="*.clj" .   # 0 skips
# optional full verification:
clojure -M:test
```
