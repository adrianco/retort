# Evaluation: clojure · llamacpp/Qwen4-35B-A3B-mtp · neutral · q4mtp · rep 1

## Summary

- **Factors:** language=clojure, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing
- **Tests:** 9 deftests passed / 0 failed / 0 skipped (9 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (implied by `test_coverage=1.0` — build+tests ran green; not re-run per skill)
- **Lint:** pass — `code_quality=0.9167` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 2 info)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `core.clj:68` POST route → `handlers/create-book` (`handlers.clj:68`) → `db/create-book!` (`db.clj:43`); test `post-creates-book-and-get-fetches-it` |
| R2 | GET /books lists all books | ✓ implemented | `core.clj:67` → `handlers/list-books` (`handlers.clj:78`) → `db/list-books` (`db.clj:58`); test `get-lists-and-filters-by-author` |
| R3 | GET /books supports ?author= filter | ✓ implemented | `handlers.clj:81` passes `?author` param; `db.clj:62-67` LIKE substring filter; test asserts 1 of 3 returned |
| R4 | GET /books/{id} returns single book (404 if absent) | ✓ implemented | `core.clj:69` → `handlers/get-book` (`handlers.clj:83`); test `get-book-by-id` covers 200/404/400 |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `core.clj:70` → `handlers/update-book` (`handlers.clj:93`) → `db/update-book!` (`db.clj:75`); test `put-replaces-book` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `core.clj:71` → `handlers/delete-book` (`handlers.clj:106`) → `db/delete-book!` (`db.clj:84`); test `delete-removes-book` (204 then 404) |
| R7 | Data stored in SQLite / embedded DB | ✓ implemented | `db.clj:1-27` `clojure.java.jdbc` + `org.xerial/sqlite-jdbc` (`deps.edn:7-8`), `books` table |
| R8 | JSON responses + appropriate status codes | ✓ implemented | `handlers.clj:8-19` `json-response`/`error-response`; 201/200/204/400/404/500 across handlers; `wrap-json-404`/`wrap-exceptions` (`core.clj:43-60`) |
| R9 | Input validation: title & author required | ✓ implemented | `handlers.clj:40-66` `validate-book` → 400; test `post-validates-input` covers missing/blank |
| R10 | GET /health health check | ✓ implemented | `core.clj:66` → `handlers/health` (`handlers.clj:21`) returns `{:status "ok"}`; test `health-endpoint-returns-ok` |
| R11 | README.md with setup/run instructions | ✓ implemented | `README.md` — requirements, `clj -M -m book-api.core`, env vars, test command |
| R12 | At least 3 unit/integration tests | ✓ implemented | 9 `deftest`s in `test/book_api/handlers_test.clj`; `test_coverage=1.0`, 0 skips |

## Build & Test

Not re-run (per evaluate-run skill §2 — stored mechanical scores are authoritative):

```text
scores.json: test_coverage=1.0  code_quality=0.9167  defect_rate=0.8698
             maintainability=0.9764  idiomatic=0.85
test_coverage=1.0  ⇒  `clj -M:test` built the project and all tests passed.
```

Test suite (`clj -M:test` → `book-api.test-runner`, exits nonzero on failure):
9 deftests driving the full Ring app via ring-mock against a fresh temp SQLite DB
per test; no `#_`, `comment`, `with-redefs` skip, or disabled tests found.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, 3 files) | 283 |
| Lines of code (tests, 2 files) | 242 |
| Files (src + test + config) | 7 (3 src, 2 test, deps.edn, README.md) |
| Dependencies (deps.edn) | 7 runtime + 1 test (ring-mock) |
| Tests total | 9 deftests |
| Tests effective | 9 |
| Skip ratio | 0% |
| Build duration | not measured (not re-run) |

## Findings

All findings are info-level enhancements (no defects):

1. [info] `?author=` filter is a case-insensitive substring match with LIKE wildcards escaped (`db.clj:32-67`) — beyond-spec robustness, test-covered.
2. [info] Extra JSON-hardening middleware: malformed/non-object body → 400, uncaught exception → JSON 500, unmatched route → JSON 404 (`core.clj:22-49`).

## Reproduce

```bash
cd "experiments/adrianco/experiment-103-qwen4-mtp/rest-api-crud-deepen/runs/agent=hermes-local_language=clojure_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                                    # stored mechanical scores (authoritative)
cat ../../../../REQUIREMENTS.json                  # pinned 12-requirement checklist
grep -rE "^\(t/deftest" test | wc -l               # 9 tests
grep -rnE "#_\(deftest|\(comment|with-redefs.*skip" test src   # (none) — no skips
# Optional full re-run (not required): clj -M:test
```
