# Evaluation: agent=hermes-local language=objc model=mlxlocal/Qwen3.6-35B-A3B prompt=neutral stack=m35 · rep 1

> **Second opinion.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.9167` and claimed **R3 (GET /books ?author= filter)** was not met.
> **Verdict: the first evaluator was CORRECT.** The author filter is genuinely unreachable
> dead code at the HTTP route. Score upheld at **11/12 = 0.9167**.

## Summary

- **Factors:** language=objc, agent=hermes-local, model=mlxlocal/Qwen3.6-35B-A3B, prompt=neutral, stack=m35
- **Status:** ok (builds, all tests pass) — but one requirement unmet
- **Requirements:** 11/12 implemented, 0 partial, 1 missing (R3)
- **Tests:** all pass (test_coverage=1.0 from scores.json); 16 TEST functions (7 DB unit + 9 HTTP/integration), ~46 assertions. No disabled tests — the 16 `SKIP` strings are runtime "server not running" guards, not skipped tests.
- **Build:** pass — `book_api` binary present; test_coverage=1.0 implies build + tests succeeded
- **Lint:** pass — code_quality=0.9667 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 1 high)

## Second-opinion finding: R3 confirmed MISSING

The first evaluator claimed the `?author=` filter is unreachable dead code. I went to the
code to disprove it and could not — it is confirmed:

1. **Query is split off the path upstream.** `Server.m:162-168` splits `rawPath` at `?`:
   for `GET /books?author=Test%20Author` it sets `fullPath = "/books"` and `query = "author=Test%20Author"`,
   then calls the handler with `path="/books"`, `query="author=..."` (`Server.m:228-231`).
2. **The unconditional `/books` match fires first.** `HTTPRequestHandler.m:70` is
   `if ([path isEqualToString:@"/books"])` with **no query check** — it returns
   `[_database getAllBooks]` and `return`s at line 77.
3. **The author block is never reached.** `HTTPRequestHandler.m:111`
   (`if ([path isEqualToString:@"/books"] && query)`) sits *after* the early return, so it
   is dead code. `getBooksByAuthor:` (`BookDatabase.m:212`) is implemented and exercised by
   the DB-level unit test `testGetBooksByAuthor` (`tests/book_api_tests.m:106`), **but no
   HTTP route ever calls it.**
4. **The HTTP filter test is a false positive.** `testFilterBooksByAuthorHTTP`
   (`tests/book_api_tests.m:329`) asserts only `httpCode == 200` and that the body
   *contains* `"Test Author"` (line 348). Because the full unfiltered list also contains
   that book, the assertion passes even though no filtering happens. It never asserts that
   books by other authors are absent, so a green test does not prove R3.

`REQUIREMENTS.json` R3 `how_to_verify` is "The list route filters by author query param."
The list route does **not** filter — it returns every book regardless of `?author=`. R3 is
unmet.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | POST /books creates a book | ✓ implemented | `HTTPRequestHandler.m:138`, `BookDatabase.m` createBookWithDictionary; test `tests/book_api_tests.m:16` |
| R2 | GET /books lists all books | ✓ implemented | `HTTPRequestHandler.m:70` → `getAllBooks`; test line 303 |
| R3 | GET /books ?author= filter | ✗ **missing** | Dead code — `HTTPRequestHandler.m:111` unreachable after line 70 early-returns; filter test (line 329) is a false positive. See above. |
| R4 | GET /books/{id} by id (404 if absent) | ✓ implemented | `HTTPRequestHandler.m:80-108`; test line 356 |
| R5 | PUT /books/{id} updates | ✓ implemented | `HTTPRequestHandler.m:202`; test line 147/383 |
| R6 | DELETE /books/{id} deletes | ✓ implemented | `HTTPRequestHandler.m:277`; test line 185/416 |
| R7 | SQLite / embedded DB | ✓ implemented | `BookDatabase.m:2` `#import <sqlite3.h>`, `CREATE TABLE` / prepared statements |
| R8 | JSON responses + status codes | ✓ implemented | NSJSONSerialization throughout; 200/201/204/400/404 constants `HTTPRequestHandler.m:7-12` |
| R9 | Validation: title + author required | ✓ implemented | `HTTPRequestHandler.m:166-173` (POST), `241-248` (PUT); test line 41/443 |
| R10 | GET /health | ✓ implemented | `HTTPRequestHandler.m:60`; test line 244 |
| R11 | README with setup/run | ✓ implemented | `README.md` present (setup + run instructions) |
| R12 | ≥3 unit/integration tests | ✓ implemented | 16 TEST functions, test_coverage=1.0 |

**11/12 implemented → requirement_coverage = 0.9167.**

## Build & Test

Not re-run — stored mechanical scores used per skill step 2 (`scores.json`):

```text
test_coverage   = 1.0    (build + all tests passed)
code_quality    = 0.9667
defect_rate     = 0.9714
maintainability = 0.7095
idiomatic       = 0.45
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source .m/.h) | ~1216 |
| Source files | 6 .m + 6 .h + 1 test |
| Dependencies | Foundation, sqlite3, libcurl (tests) |
| Test functions | 16 |
| Tests effective | all pass (no disabled tests) |
| Skip ratio | 0% (SKIP strings are runtime guards) |

## Findings

1. [high] R3 — GET /books ?author= filter is unreachable dead code at the HTTP route (`HTTPRequestHandler.m:70` vs `:111`); DB method `getBooksByAuthor:` exists but is never called by a route; HTTP filter test is a false positive.

## Reproduce

```bash
cd experiments/adrianco/experiment-100-qwen4-35b/rest-api-crud/runs/agent=hermes-local_language=objc_model=mlxlocal/Qwen3.6-35B-A3B_prompt=neutral_stack=m35/rep1
cat scores.json
sed -n '160,170p' Server.m            # path/query split
sed -n '69,127p' HTTPRequestHandler.m # /books match precedes ?author= block
sed -n '329,354p' tests/book_api_tests.m  # false-positive filter test
```
