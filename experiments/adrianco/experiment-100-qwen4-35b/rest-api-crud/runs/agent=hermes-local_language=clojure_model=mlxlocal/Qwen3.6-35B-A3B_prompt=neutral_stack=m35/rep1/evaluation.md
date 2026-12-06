# Evaluation: agent=hermes-local_language=clojure_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35 · rep 1

*Second-opinion re-check of a prior evaluation (requirement_coverage=0.8333, R1 and R5 marked missing).*

## Summary

- **Factors:** language=clojure, model=mlxlocal/Qwen3.6-35B-A3B, agent=hermes-local, prompt=neutral, stack=m35
- **Status:** ok (run succeeded); fails conformance on R1 and R5 over real HTTP
- **Requirements:** 10/12 implemented, 0 partial, 2 missing (pinned REQUIREMENTS.json)
- **Tests:** 8 deftests, all passed (test_coverage=1.0 from scores.json), 0 skipped (8 effective)
- **Build:** pass (derived from test_coverage=1.0; not re-run)
- **Lint:** code_quality=0.667 (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 6 items in `findings.jsonl` (0 critical, 2 high, 1 medium, 2 low, 1 info)

## Second-opinion verdict on the prior claims

| Claim | Verdict | What I checked |
|---|---|---|
| R1: POST body never read under real Jetty | **Confirmed** | `core.clj:32-36` `parse-json-body` handles only a String `:body`. Ring's spec gives the request `:body` as an InputStream. I grepped `src/` for `wrap-json`, `slurp`, `InputStream` and `wrap-defaults` and found none. The handler is wrapped only by `wrap-params` (`core.clj:100`). `ring/ring-json` is in project.clj but never required. The tests are green only because `core_test.clj:26` assoc's a JSON **String** onto the mock request, which hides the bug. |
| R5: PUT updates nothing / 500 | **Confirmed** | `core.clj:79` uses the same parser, so `params` is `{}`. `db.clj:43` `jdbc/update!` with `{}` produces an empty SET clause, which raises an SQLException. Nothing in `make-app` catches it, so the response is 500. |

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✗ missing | Body is never parsed from an InputStream (`core.clj:32-36`). Over HTTP it always returns 400. |
| R2 | GET /books lists all | ✓ implemented | `core.clj:55-59`, `db.clj:27`; test `list-books` |
| R3 | ?author= filter | ✓ implemented | `core.clj:56` via `wrap-params` query-params; `db.clj:31`; test `list-books` |
| R4 | GET /books/{id} (404 if absent) | ✓ implemented | `core.clj:70-74`; test `get-single-book` |
| R5 | PUT /books/{id} updates | ✗ missing | Same parsing bug (`core.clj:79`). `db.clj:43` then runs an empty update, so the response is 500. |
| R6 | DELETE /books/{id} | ✓ implemented | `core.clj:88-95`, returns 204 or 404; tests `delete-book` and `delete-nonexistent-book` |
| R7 | SQLite storage | ✓ implemented | `db.clj` clojure.java.jdbc with sqlite-jdbc; `books.db` |
| R8 | JSON and status codes | ✓ implemented | `core.clj:9-22` returns 200/201/204/400/404 with application/json |
| R9 | title/author validation | ✓ implemented | `core.clj:26-30`; test `create-book-validation`. The validator is correct; the input it receives is the R1 problem. |
| R10 | GET /health | ✓ implemented | `core.clj:50-52`; test `health-check` |
| R11 | README with setup/run | ✓ implemented | `README.md` (`lein run`, `lein test`, curl examples) |
| R12 | ≥3 tests | ✓ implemented | 8 deftests in `test/book_api/core_test.clj`; test_coverage=1.0 |

requirement_coverage = 10/12 = **0.8333**

## Build & Test

Not re-run, per the skill. Stored scores come from `scores.json`: test_coverage=1.0, code_quality=0.667, defect_rate=0.091, maintainability=0.935, idiomatic=0.6.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 159 (core.clj 112, db.clj 47) |
| Test LOC | 138 |
| Files (source+test) | 3 |
| Dependencies | 8 (+1 dev) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R1: POST /books cannot create a book over real HTTP because the JSON body is never read
2. [high] R5: PUT /books/{id} updates nothing over real HTTP and returns 500
3. [medium] A duplicate isbn raises an unhandled exception and returns 500
4. [low] PUT accepts arbitrary keys with no validation
5. [low] The README's custom port argument is ignored (`-main [& [_ port]]`)

## Reproduce

```bash
cd <run_dir>
cat scores.json
grep -rn "wrap-json\|slurp\|InputStream\|wrap-defaults" src/   # no matches
sed -n 32,36p src/book_api/core.clj; sed -n 100p src/book_api/core.clj
sed -n 24,27p test/book_api/core_test.clj
```
