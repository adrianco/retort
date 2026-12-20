# Evaluation: agent=hermes-local language=clojure model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=clojure, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 6 deftest / 29 assertions passed, 0 failed, 0 skipped (6 effective)
- **Build:** pass (test_coverage=1.0 from scores.json — build + all tests passed)
- **Lint:** pass — 1 low latent-dependency warning (see findings)
- **Architecture:** `core.clj` (Compojure routes + Ring middleware: body parsing, keyword/params, exception wrapping) → `handlers.clj` (HTTP logic, JSON, validation, status codes) → `db.clj` (SQLite persistence via clojure.java.jdbc). `run-summary` skill not invoked (not available in this session's skill list); structure is small and documented here instead.
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 1 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `core.clj:38` route → `handlers.clj:30 create-book` → `db.clj:17 create-book!`; returns 201 + Location |
| R2 | GET /books lists all books | ✓ implemented | `core.clj:39` → `handlers.clj:26 list-books` → `db.clj:26 all-books`; `list-and-author-filter-test` asserts count 2 |
| R3 | GET /books ?author= filter | ✓ implemented | `db.clj:27-28` LIKE filter; `handlers_test.clj:46` ?author=gibson → 1 result (substring, case-insensitive) |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `core.clj:40` → `handlers.clj:42 get-one`; `not-found-test` asserts 404 for /books/42 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `core.clj:41` → `handlers.clj:48 update-book` → `db.clj:34 update-book!`; `update-and-delete-test` asserts 200 + new title |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `core.clj:42` → `handlers.clj:60 delete-book` → `db.clj:38 delete-book!`; returns 204, then GET→404 |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `deps.edn` org.xerial/sqlite-jdbc; `db.clj:4-15` db-spec + CREATE TABLE books |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `handlers.clj:6 json-response`; 201/200/204/400/404/500 across handlers & `core.clj:33` |
| R9 | Input validation: title and author required | ✓ implemented | `handlers.clj:14-21 validate`; `validation-test` asserts 400 for missing/blank title/author |
| R10 | GET /health health check | ✓ implemented | `core.clj:37` → `handlers.clj:23 health` → `{"status":"ok"}`; `health-test` asserts 200 |
| R11 | README.md with setup & run instructions | ✓ implemented | `README.md` — requirements, run (`clj -M -m book-api.core`), env vars, test, API table, curl examples |
| R12 | At least 3 unit/integration tests | ✓ implemented | `handlers_test.clj` 6 deftests / 29 assertions; test_coverage=1.0 |

No requirement is partial or missing. The implementation also handles edge cases beyond spec: malformed-JSON → 400, non-object body → 400, non-integer id → 400, non-integer year → 400, PUT on absent id → 404, a catch-all 404 route, and a top-level exception wrapper → 500.

## Build & Test

Not re-run — stored mechanical scores used per skill (scores.json):

```text
test_coverage   = 1.0    (build + all tests passed)
code_quality    = 0.8333
maintainability = 0.9763
idiomatic       = 0.8
defect_rate     = 0.2195
token_efficiency= 0.0055
```

Agent's own verification (from `_agent_stdout.log`):

```text
clj -M:test — 6 tests, 29 assertions, 0 failures/errors
Real Jetty server via curl: health, create 201, author filter, get,
  invalid 400, PUT, DELETE 204, subsequent GET 404
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src + test, .clj) | 240 |
| Source files (clj) | 5 |
| Files (excl. .cpcache/.git/*.db) | 18 |
| Dependencies (deps.edn :mvn/version) | 8 |
| Tests total (deftest) | 6 |
| Assertions | 29 |
| Tests effective | 6 |
| Skip ratio | 0% |
| Build/test | pass (test_coverage=1.0) |

## Findings

Full list in `findings.jsonl`:

1. [low] `db.clj` uses `clojure.string/replace` and `clojure.string/blank?` (db.clj:24,27) without requiring `clojure.string` — resolves only via transitive load order through `handlers.clj`. Latent; tests currently pass.
2. [info] Author filter is a case-insensitive substring match (`LIKE %..%`), not exact — satisfies R3; noted for cross-run comparison.

## Reproduce

```bash
cd "experiments/adrianco/experiment-116-muse-glimmer-15/rest-api-crud/runs/agent=hermes-local_language=clojure_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                 # stored mechanical scores (test_coverage=1.0)
cat ../../../../REQUIREMENTS.json   # pinned 12-requirement checklist
grep -rcE "\(deftest" test      # 6 deftests
# To actually run (not required for eval):
clj -M:test
```
