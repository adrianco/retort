# Evaluation: rest-api-crud · clojure / Qwen4-35B-A3B-mtp (q4mtp) · rep 1

## Summary

- **Factors:** language=clojure, agent=hermes-local, model=llamacpp/Qwen4-35B-A3B-mtp, prompt=neutral, effort=default, stack=q4mtp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`)
- **Tests:** 9 passed / 0 failed / 0 skipped (9 effective, 58 assertions)
- **Build:** pass (via `test_coverage=1.0`, scores.json)
- **Lint:** pass — `code_quality=1.0` (scores.json)
- **Architecture:** `summary/` not generated (run-summary skill unavailable in this session)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 3 info — all enhancements beyond spec)

Stored scores (scores.json): `test_coverage=1.0`, `code_quality=1.0`, `defect_rate=1.0`, `maintainability=0.972`, `idiomatic=0.88`, `token_efficiency=0.0049`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book (title, author, year, isbn) | ✓ implemented | `core.clj:98` route → `handlers.clj:74-82` create-book → `db.clj:44-57` insert-book! (201 + Location) |
| R2 | GET /books lists all books | ✓ implemented | `core.clj:97` → `handlers.clj:70-72` → `db.clj:59-72` list-books |
| R3 | GET /books supports ?author= filter | ✓ implemented | `core.clj:97` `[author]`, `db.clj:63-72` LIKE filter; test `handlers_test.clj:138-143` |
| R4 | GET /books/{id} single book (404 if absent) | ✓ implemented | `handlers.clj:84-90`; 404 path tested `handlers_test.clj:154-157` |
| R5 | PUT /books/{id} updates a book | ✓ implemented | `handlers.clj:92-102` → `db.clj:81-89` update-book!; test `handlers_test.clj:163-182` |
| R6 | DELETE /books/{id} deletes a book | ✓ implemented | `handlers.clj:104-110` → `db.clj:91-95`; 204 tested `handlers_test.clj:184-195` |
| R7 | Data stored in SQLite/embedded DB | ✓ implemented | `db.clj:7-29` sqlite-jdbc db-spec + CREATE TABLE; `deps.edn` org.xerial/sqlite-jdbc |
| R8 | JSON responses with appropriate status codes | ✓ implemented | `handlers.clj:11-22` json-response; 201/200/204/400/404/500 across handlers |
| R9 | Input validation: title and author required | ✓ implemented | `handlers.clj:35-61` validated-book (400); tests `handlers_test.clj:98-126` |
| R10 | GET /health endpoint | ✓ implemented | `core.clj:96` → `handlers.clj:66-68`; test `handlers_test.clj:59-65` |
| R11 | README.md with setup and run instructions | ✓ implemented | `README.md` — run/test/env/API/curl sections |
| R12 | At least 3 unit/integration tests | ✓ implemented | 9 deftests, 58 assertions; `test_coverage=1.0` |

## Build & Test

```text
clj -M:test   (not re-run — read from scores.json / agent stdout)
9 tests, 58 assertions, 0 failures, 0 errors
```

Build+test gate passed: `test_coverage=1.0` in scores.json. Agent stdout additionally
reports a live Jetty + curl smoke of 28/28 checks. No skipped/disabled tests found
(`grep` for skip markers returned none).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (src+test, .clj) | 567 (355 src / 227 test) |
| Files (excl. build artifacts + harness `_*`/dotfiles) | 10 |
| Dependencies (deps.edn :mvn/version) | 8 |
| Tests total | 9 |
| Tests effective | 9 |
| Skip ratio | 0% |
| Assertions | 58 |

## Findings

All findings are info-level enhancements beyond the spec (no deductions):

1. [info] Author filter is SQL-injection/wildcard safe (`db.clj:31-42,69-72`)
2. [info] Custom JSON 500 exception middleware — ring-core ships none (`core.clj:72-87`)
3. [info] Accepts urlencoded form bodies in addition to JSON (`core.clj:48-50`)

## Reproduce

```bash
cd "experiments/adrianco/experiment-104-metaharness-mtp/rest-api-crud/runs/agent=hermes-local_effort=default_language=clojure_model=llamacpp/Qwen4-35B-A3B-mtp_prompt=neutral_stack=q4mtp/rep1"
cat scores.json                         # stored mechanical scores (build/test/lint)
grep -rc deftest test/                  # test count (9 deftests)
grep -rnE '\^:skip|#_\(deftest|with-redefs.*skip' test/   # skip scan (none)
find src test -name '*.clj' -exec wc -l {} +              # LOC
# clj -M:test   # optional: re-run suite (build+test ~slow JVM; not required)
```
